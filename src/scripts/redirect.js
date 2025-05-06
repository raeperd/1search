import { bangs } from '../data/bangs.js'

// First check if service worker is supported and registered
const checkServiceWorker = async () => {
	if ('serviceWorker' in navigator) {
		try {
			// Check if service worker is already registered and controlling the page
			const registrations = await navigator.serviceWorker.getRegistrations()
			return registrations.length > 0 && navigator.serviceWorker.controller != null
		} catch (error) {
			console.error('Error checking service worker:', error)
			return false
		}
	}
	return false
}

// Handle client-side redirects for search queries only if service worker is not active
const handleRedirection = async () => {
	const urlParams = new URLSearchParams(window.location.search)
	const query = urlParams.get('q')

	if (!query || query.trim() === '') {
		return
	}

	// Skip client-side redirection if service worker is active
	const isServiceWorkerActive = await checkServiceWorker()
	if (isServiceWorkerActive) {
		console.log('Service worker is active, skipping client-side redirection')
		return
	}

	// If no service worker, perform client-side redirection
	const redirectUrl = getBangRedirectUrl(query)
	if (redirectUrl) {
		window.location.replace(redirectUrl)
	}
}

function getBangRedirectUrl(query) {
	const match = query.match(/!(\S+)/i)
	const bangCandidate = match ? match[1].toLowerCase() : 'g'
	const selectedBang = bangs[bangCandidate]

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

// Execute redirection
handleRedirection()
