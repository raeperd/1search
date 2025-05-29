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
			mode: 'production',
			strategies: 'injectManifest',
			devOptions: {
				type: 'module',
				enabled: true,
				navigateFallback: '/'
			},
			registerType: 'autoUpdate',
			injectRegister: 'auto',
			manifest: {
				name: '1search',
				short_name: '1search',
				description: 'Better bang search alternative',
				theme_color: '#3b82f6',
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
			filename: 'sw.js',
			srcDir: 'src',
			injectManifest: {
				swSrc: 'src/sw.ts',
				swDest: 'dist/sw.js',
				globPatterns: ['**/*.{css,js,html,svg,png,ico,txt}'],
				maximumFileSizeToCacheInBytes: 5 * 1024 * 1024 // 5 MB limit
			},
			experimental: {
				directoryAndTrailingSlashHandler: true
			}
		})
	],
	vite: {
		plugins: [tailwindcss()],
		resolve: {
			alias: {
				'@': path.resolve(__dirname, './src')
			}
		}
	}
})
