// Downloads a diverse corpus of real charts from Chorus Encore into `parity/corpus/<md5>/`.
//
// Usage (from anywhere):
//   node parity/fetch-corpus.mjs            # download every chart listed in parity/corpus.json
//   node parity/fetch-corpus.mjs --select   # (re)select charts via the search API, rewrite corpus.json, then download
//
// The chosen md5s are stored in `parity/corpus.json` (commit it) so the corpus is reproducible.
// `parity/corpus/` itself is gitignored. Downloads are sequential with a short delay between them.

import { existsSync, mkdirSync, readFileSync, readdirSync, renameSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

import { SngStream } from 'parse-sng'

const here = dirname(fileURLToPath(import.meta.url))
const corpusJsonPath = join(here, 'corpus.json')
const corpusDir = join(here, 'corpus')

const API = 'https://api.enchor.us/search/advanced'
const FILES = 'https://files.enchor.us'
const DELAY_MS = 1500
const MAX_SNG_BYTES = 150 * 1024 * 1024

const sleep = ms => new Promise(resolve => setTimeout(resolve, ms))

/** Each entry: a reason label, a search body, and which result indices to take from the first page. */
const selections = [
	{ reason: '5-lane drums', body: { instrument: 'drums', drumType: 'fiveLane' }, take: [0, 9, 23] },
	{ reason: '4-lane pro drums', body: { instrument: 'drums', drumType: 'fourLanePro' }, take: [1, 12, 30] },
	{ reason: '4-lane drums', body: { instrument: 'drums', drumType: 'fourLane' }, take: [2, 17] },
	{ reason: 'GHL 6-fret', body: { instrument: 'guitarghl' }, take: [0, 11, 27] },
	{ reason: 'GHL bass', body: { instrument: 'bassghl' }, take: [3] },
	{ reason: 'keys', body: { instrument: 'keys' }, take: [4, 21] },
	{ reason: 'vocals', body: { hasVocals: true }, take: [0, 14, 33] },
	{ reason: 'lyrics', body: { hasLyrics: true, hasVocals: false }, take: [2, 19] },
	{ reason: 'open notes', body: { hasOpenNotes: true }, take: [5, 26] },
	{ reason: 'tap notes', body: { hasTapNotes: true }, take: [6, 29] },
	{ reason: 'solo sections', body: { hasSoloSections: true }, take: [7] },
	{ reason: 'roll lanes', body: { hasRollLanes: true }, take: [1, 15] },
	{ reason: '2x kick', body: { has2xKick: true }, take: [8] },
	{ reason: 'forced notes', body: { hasForcedNotes: true }, take: [10] },
	{ reason: 'has issues', body: { hasIssues: true }, take: [0, 6, 13, 24, 40] },
	{ reason: 'modchart', body: { modchart: true }, take: [0] },
	{ reason: 'video background', body: { hasVideoBackground: true }, take: [3] },
	{ reason: 'very old', body: { sort: { type: 'modifiedTime', direction: 'asc' } }, take: [0, 5, 18, 37] },
	{ reason: 'very new', body: { sort: { type: 'modifiedTime', direction: 'desc' } }, take: [0, 9, 22] },
	{ reason: 'very long (9-15 min)', body: { minLength: 9, maxLength: 15 }, take: [2] },
	{ reason: 'very short (<1 min)', body: { maxLength: 1 }, take: [4] },
	{ reason: 'Harmonix (.mid)', body: { charter: { value: 'Harmonix', exact: false, exclude: false } }, take: [0, 7, 19] },
	{ reason: 'Neversoft (.mid)', body: { charter: { value: 'Neversoft', exact: false, exclude: false } }, take: [0, 6] },
]

async function search(body) {
	const response = await fetch(API, {
		method: 'POST',
		headers: { 'Content-Type': 'application/json' },
		body: JSON.stringify({ per_page: 50, page: 1, ...body }),
	})
	if (!response.ok) {
		throw new Error(`Search failed (${response.status}): ${JSON.stringify(body)}\n${await response.text()}`)
	}
	return (await response.json()).data
}

async function selectCorpus() {
	const chosen = new Map()
	for (const selection of selections) {
		const results = await search(selection.body)
		for (const index of selection.take) {
			// Walk forward from `index` until an unused chart is found
			for (let i = index; i < results.length; i++) {
				const chart = results[i]
				if (!chosen.has(chart.md5)) {
					chosen.set(chart.md5, {
						md5: chart.md5,
						hasVideoBackground: !!chart.hasVideoBackground,
						reason: selection.reason,
						name: chart.name,
						artist: chart.artist,
						charter: chart.charter,
						modifiedTime: chart.modifiedTime,
					})
					break
				}
			}
		}
		await sleep(500)
	}
	const corpus = [...chosen.values()]
	writeFileSync(corpusJsonPath, JSON.stringify(corpus, null, '\t') + '\n')
	console.log(`Selected ${corpus.length} charts -> ${corpusJsonPath}`)
	return corpus
}

async function extractSng(bytes, destination) {
	const tempDestination = destination + '.partial'
	rmSync(tempDestination, { recursive: true, force: true })
	mkdirSync(tempDestination, { recursive: true })

	const source = new ReadableStream({
		start(controller) {
			controller.enqueue(bytes)
			controller.close()
		},
	})
	const sngStream = new SngStream(source, { generateSongIni: true })

	await new Promise((resolve, reject) => {
		sngStream.on('file', async (fileName, fileStream, nextFile) => {
			try {
				const chunks = []
				const reader = fileStream.getReader()
				for (;;) {
					const { done, value } = await reader.read()
					if (done) break
					chunks.push(value)
				}
				writeFileSync(join(tempDestination, fileName), Buffer.concat(chunks))
				if (nextFile) {
					nextFile()
				} else {
					resolve()
				}
			} catch (err) {
				reject(err)
			}
		})
		sngStream.on('error', reject)
		sngStream.start()
	})

	rmSync(destination, { recursive: true, force: true })
	// Windows (antivirus/indexer) can briefly lock fresh files; retry the rename a few times
	for (let attempt = 0; ; attempt++) {
		try {
			renameSync(tempDestination, destination)
			break
		} catch (err) {
			if (attempt >= 10) throw err
			await sleep(500)
		}
	}
}

async function download(entry) {
	const destination = join(corpusDir, entry.md5)
	if (existsSync(destination) && readdirSync(destination).length > 0) {
		return 'cached'
	}
	const url = `${FILES}/${entry.md5}${entry.hasVideoBackground ? '_novideo' : ''}.sng`
	const response = await fetch(url)
	if (!response.ok) {
		throw new Error(`Download failed (${response.status}): ${url}`)
	}
	const length = Number(response.headers.get('content-length') ?? 0)
	if (length > MAX_SNG_BYTES) {
		throw new Error(`Skipping ${url}: too large (${length} bytes)`)
	}
	const bytes = new Uint8Array(await response.arrayBuffer())
	await extractSng(bytes, destination)
	return `${(bytes.length / 1024 / 1024).toFixed(1)} MB`
}

async function main() {
	const select = process.argv.includes('--select') || !existsSync(corpusJsonPath)
	const corpus = select ? await selectCorpus() : JSON.parse(readFileSync(corpusJsonPath, 'utf8'))
	mkdirSync(corpusDir, { recursive: true })

	// Remove folders that are no longer part of corpus.json
	const wanted = new Set(corpus.map(entry => entry.md5))
	for (const name of readdirSync(corpusDir)) {
		if (!wanted.has(name) && !name.startsWith('synthetic-')) {
			rmSync(join(corpusDir, name), { recursive: true, force: true })
		}
	}

	let failures = 0
	for (const [i, entry] of corpus.entries()) {
		const label = `[${i + 1}/${corpus.length}] ${entry.md5} (${entry.reason}) ${entry.artist} - ${entry.name}`
		try {
			const result = await download(entry)
			console.log(`${label}: ${result}`)
			if (result !== 'cached') {
				await sleep(DELAY_MS)
			}
		} catch (err) {
			failures++
			console.error(`${label}: FAILED: ${err?.message ?? err}`)
			await sleep(DELAY_MS)
		}
	}

	const formats = { chart: 0, mid: 0 }
	for (const entry of corpus) {
		const folder = join(corpusDir, entry.md5)
		if (!existsSync(folder)) continue
		const names = readdirSync(folder).map(name => name.toLowerCase())
		if (names.some(name => name.endsWith('.mid'))) formats.mid++
		if (names.some(name => name.endsWith('.chart'))) formats.chart++
	}
	console.log(`Done. ${corpus.length - failures}/${corpus.length} charts present (.mid: ${formats.mid}, .chart: ${formats.chart}).`)
	if (failures > 0) {
		process.exitCode = 1
	}
}

main()
