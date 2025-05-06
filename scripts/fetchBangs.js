import fs from 'fs'
import path from 'path'
import { fileURLToPath } from 'url'

const __dirname = path.dirname(fileURLToPath(import.meta.url))

async function fetchBangs() {
	try {
		console.log('Fetching bangs from Kagi...')
		const response = await fetch(
			'https://raw.githubusercontent.com/kagisearch/bangs/refs/heads/main/data/bangs.json'
		)
		const bangs = await response.json()

		const dataDir = path.join(__dirname, '..', 'src', 'data')
		if (!fs.existsSync(dataDir)) {
			fs.mkdirSync(dataDir, { recursive: true })
		}

		const filePath = path.join(dataDir, 'bangs.js')
		const bangsMap = bangs.reduce((acc, bang) => {
			acc[bang.t] = bang
			return acc
		}, {})
		const fileContent = `// Auto-generated from Kagi's bangs.json
export const bangs = ${JSON.stringify(bangsMap, null, 2)};`

		fs.writeFileSync(filePath, fileContent)
		console.log('Bangs data has been saved to src/data/bangs.js')
	} catch (error) {
		console.error('Error fetching bangs:', error)
		process.exit(1)
	}
}

fetchBangs()
