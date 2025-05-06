/// <reference types="astro/client" />

// Declare virtual modules for PWA integration
declare module 'virtual:pwa-info' {
	export interface PwaInfo {
		webManifest: {
			href: string
			linkTag: string
			name: string
			short_name: string
			start_url: string
			display: string
			background_color: string
			theme_color: string
			description: string
			icons: Array<{
				src: string
				sizes: string
				type: string
				purpose?: string
			}>
		}
	}
	export const pwaInfo: PwaInfo | undefined
}

declare module 'virtual:pwa-register' {
	export interface RegisterSWOptions {
		immediate?: boolean
		onNeedRefresh?: () => void
		onOfflineReady?: () => void
		onRegistered?: (registration: ServiceWorkerRegistration) => void
		onRegisterError?: (error: Error) => void
	}

	export function registerSW(options?: RegisterSWOptions): (reloadPage?: boolean) => Promise<void>
}
