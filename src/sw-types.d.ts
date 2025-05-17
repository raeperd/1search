/// <reference lib="webworker" />

// Add service worker types
declare interface Window extends ServiceWorkerGlobalScope {}

// Define the structure of the bang data
interface Bang {
	s: string // shortcut
	d: string // description
	t: string // tags
	u: string // url template
	c: string // category
	sc?: string // subcategory (optional)
}

interface BangsMap {
	[key: string]: Bang
}

// Extend the WorkboxPrecacheController's injected manifest
interface WorkboxPrecaching {
	__WB_MANIFEST: Array<{
		url: string
		revision: string | null
	}>
}

declare global {
	// Extend the ServiceWorkerGlobalScope with workbox manifest
	interface ServiceWorkerGlobalScope extends WorkboxPrecaching {}

	// Add FetchEvent interface if not already available
	interface FetchEvent extends ExtendableEvent {
		request: Request
		respondWith(response: Response | Promise<Response>): void
	}

	// Add ExtendableMessageEvent interface if not already available
	interface ExtendableMessageEvent extends ExtendableEvent {
		data: any
		source: Client | ServiceWorker | MessagePort | null
		ports: ReadonlyArray<MessagePort>
	}
}
