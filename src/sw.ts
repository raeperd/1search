/// <reference lib="webworker" />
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

function getBangRedirectUrl(query: string): string | null {
	const match = query.match(/!(\S+)/i)
	const bangCandidate = match ? match[1].toLowerCase() : 'g'

	// Type assertion to handle the TypeScript index error
	// Cast to unknown first and then to our BangsMap type
	const selectedBang = (bangs as unknown as BangsMap)[bangCandidate]

	if (!selectedBang) {
		return null
	}

	// Remove the first bang from the query
	const cleanQuery = query.replace(/!\S+\s*/i, '').trim()

	// Format of the url is:
	// https://www.google.com/search?q={{{s}}}
	const searchUrl = selectedBang.u.replace(
		'{{{s}}}',
		// Replace %2F with / to fix formats like "!ghr+t3dotgg/unduck"
		encodeURIComponent(cleanQuery).replace(/%2F/g, '/')
	)

	return searchUrl
}
