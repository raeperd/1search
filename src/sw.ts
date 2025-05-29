/// <reference path="./sw-types.d.ts" />

// Direct import of the bangs data
import { bangs } from './data/bangs.js'
import { cleanupOutdatedCaches, precacheAndRoute } from 'workbox-precaching'

// Message event handling
// @ts-ignore - ExtendableMessageEvent type is defined in sw-types.d.ts
self.addEventListener('message', (event: ExtendableMessageEvent) => {
	if (event.data && event.data.type === 'SKIP_WAITING') {
		self.skipWaiting()
	}
})

// Clean up old cache versions
cleanupOutdatedCaches()

// Precache static assets
// @ts-ignore - self.__WB_MANIFEST is injected by workbox at build time
precacheAndRoute(self.__WB_MANIFEST)

// Force new cache for bangs data
self.addEventListener('activate', () => {
	self.clients.claim()
})

// Handle bang redirections
// @ts-ignore - FetchEvent type is defined in sw-types.d.ts
self.addEventListener('fetch', (event: FetchEvent) => {
	const url = new URL(event.request.url)

	// Only handle navigation requests from our origin with query parameter 'q'
	if (event.request.mode === 'navigate' && url.origin === self.location.origin && url.searchParams.has('q')) {
		const query = url.searchParams.get('q')
		if (query && query.trim() !== '') {
			const redirectUrl = getBangRedirectUrl(query)
			if (redirectUrl) {
				event.respondWith(Response.redirect(redirectUrl, 302))
				return
			}
		}
	}
})

// Pre-compiled regex patterns for bang extraction and cleaning - support both 1 and ! patterns
const BANG_EXTRACT_RE = /(?:1|!)([a-z0-9+\-_\/]+)/i // Extract bang command with either 1 or ! prefix
const BANG_CLEAN_RE = /(?:1|!)[a-z0-9+\-_\/]+\s*/i // Remove the first bang (1 or !) and following whitespace

function getBangRedirectUrl(query: string): string | null {
	let bangKey: string
	let remainingQuery: string

	// 1) Try to extract a bang command
	const bangMatch = BANG_EXTRACT_RE.exec(query)

	if (bangMatch && bangMatch[1]) {
		// A bang was explicitly found
		bangKey = bangMatch[1].toLowerCase()
		// Clean the query by removing the first bang and any trailing space
		remainingQuery = query.replace(BANG_CLEAN_RE, '').trim()
	} else {
		// No bang found, or invalid bang match; default to 'g'
		bangKey = 'g'
		remainingQuery = query.trim() // The entire query is the search term, avoid unnecessary regex replace
	}

	// 2) Look up the bang configuration
	const selectedBang = (bangs as unknown as BangsMap)[bangKey]
	if (!selectedBang) {
		// This handles cases where the extracted bang isn't in the map,
		// or if the default 'g' itself is somehow missing.
		return null
	}

	// 3) Encode the search query, fixing URL-encoded slashes inline
	const encodedQuery = encodeURIComponent(remainingQuery).replace(/%2F/g, '/')

	// 4) Interpolate the encoded query into the bang's URL template
	let searchUrl: string
	if (bangKey === 'g') {
		// Optimize for the default Google search case
		searchUrl = 'https://google.com/search?q=' + encodedQuery
	} else {
		searchUrl = selectedBang.u.replace('{{{s}}}', encodedQuery)
	}

	return searchUrl
}
