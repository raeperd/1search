// @ts-check
import { defineConfig } from 'astro/config'
import AstroPWA from '@vite-pwa/astro'
import tailwindcss from '@tailwindcss/vite'
import { fileURLToPath } from 'url'
import path from 'path'
import react from '@astrojs/react'

const __dirname = path.dirname(fileURLToPath(import.meta.url))

// https://astro.build/config
export default defineConfig({
	prefetch: true,
	integrations: [
		react(),
		AstroPWA({
			registerType: 'autoUpdate',
			injectRegister: 'auto',
			manifest: {
				name: '1search',
				short_name: '1search',
				description: 'Better bang search alternative',
				theme_color: '#4A90E2',
				background_color: '#ffffff',
				display: 'standalone',
				icons: [
					{
						src: 'android-chrome-192x192.png',
						sizes: '192x192',
						type: 'image/png'
					},
					{
						src: 'android-chrome-512x512.png',
						sizes: '512x512',
						type: 'image/png'
					},
					{
						src: 'android-chrome-512x512.png',
						sizes: '512x512',
						type: 'image/png',
						purpose: 'any maskable'
					},
					{
						src: 'apple-touch-icon.png',
						sizes: '180x180',
						type: 'image/png',
						purpose: 'apple touch icon'
					},
					{
						src: 'favicon-32x32.png',
						sizes: '32x32',
						type: 'image/png'
					},
					{
						src: 'favicon-16x16.png',
						sizes: '16x16',
						type: 'image/png'
					}
				]
			},
			devOptions: {
				enabled: true,
				type: 'module'
			},
			strategies: 'injectManifest',
			injectManifest: {
				injectionPoint: undefined,
				globPatterns: ['**/*.{css,js,html,svg,png,ico,txt}'],
				maximumFileSizeToCacheInBytes: 3 * 1024 * 1024
			},
			srcDir: 'src',
			filename: 'sw.ts',
			includeAssets: ['favicon.ico', '*.svg'],
			// Add a manual navigation fallback
			workbox: {
				navigateFallback: '/'
			}
		})
	],
	vite: {
		build: {
			sourcemap: true,
			assetsInlineLimit: 0 // Don't inline large assets
		},
		plugins: [tailwindcss()],
		// Ensure large files are supported for the service worker
		optimizeDeps: {
			// This helps with the large bangs.js file
			exclude: []
		},
		resolve: {
			alias: {
				'@': path.resolve(__dirname, './src')
			}
		}
	}
})
