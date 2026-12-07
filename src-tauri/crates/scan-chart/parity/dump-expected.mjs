// Runs the original JS `scanChartFolder` (BridgeHero/node_modules/scan-chart) on every folder in
// `parity/corpus/` and writes the result to `parity/expected/<folder>.json`.
//
// Usage: node parity/dump-expected.mjs [--include-bchart] [--only <substring>]
//
// Folders whose name ends in `-bchart` are always scanned with `includeBChart: true`.
//
// It also writes `parity/expected/<folder>.parsed.json`: the result of `parseChartFile` on the folder's chart file
// (chosen and configured like `scanChartFolder` does), as `{ ok: ParsedChart }` or `{ error: message }`. Phrase objects
// there are reduced to their documented properties (the JS leaks internal `type`/`velocity`/`channel` fields).
//
// Files are passed in JS default sort order (UTF-16 code unit order) of their names, each as a fresh
// Uint8Array with its own ArrayBuffer (exifreader reads `data.buffer`, so pooled Node Buffers must not leak in).
// `tests/parity.rs` passes the files to the Rust port in the same order.
//
// Each folder is scanned in a worker thread with a timeout: some malformed inputs make the JS loop forever.
// No expected file is written for those (the Rust test then reports them as missing, not as failures).

import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { Worker, isMainThread, parentPort, workerData } from 'node:worker_threads'

const TIMEOUT_MS = 30_000

if (isMainThread) {
	const here = dirname(fileURLToPath(import.meta.url))
	const corpusDir = join(here, 'corpus')
	const expectedDir = join(here, 'expected')
	const includeBChart = process.argv.includes('--include-bchart')
	const onlyIndex = process.argv.indexOf('--only')
	const only = onlyIndex >= 0 ? process.argv[onlyIndex + 1] ?? '' : ''

	mkdirSync(expectedDir, { recursive: true })

	const folders = readdirSync(corpusDir)
		.filter(name => !name.endsWith('.partial') && name.includes(only) && statSync(join(corpusDir, name)).isDirectory())
		.sort()

	let count = 0
	const timedOut = []
	for (const folder of folders) {
		const expectedPath = join(expectedDir, `${folder}.json`)
		const result = await scanInWorker(join(corpusDir, folder), includeBChart || folder.endsWith('-bchart'))
		if (result === null) {
			timedOut.push(folder)
			if (existsSync(expectedPath)) rmSync(expectedPath)
			console.log(`${folder}: TIMED OUT (the JS does not terminate on this input); no expected output written`)
			continue
		}
		writeFileSync(expectedPath, result.json)
		const parsedPath = join(expectedDir, `${folder}.parsed.json`)
		if (result.parsedJson === null) {
			if (existsSync(parsedPath)) rmSync(parsedPath)
		} else {
			writeFileSync(parsedPath, result.parsedJson)
		}
		count++
		console.log(`${folder}: ${result.summary}`)
	}

	console.log(`Wrote ${count} expected results to ${expectedDir}${timedOut.length ? ` (${timedOut.length} timed out)` : ''}`)
} else {
	const require = createRequire(import.meta.url)
	const { scanChartFolder, parseChartFile } = require('scan-chart')
	const { folderPath, includeBChart } = workerData

	const files = readdirSync(folderPath)
		.filter(name => statSync(join(folderPath, name)).isFile())
		.sort()
		.map(fileName => {
			const buffer = readFileSync(join(folderPath, fileName))
			const data = new Uint8Array(buffer.length)
			data.set(buffer)
			return { fileName, data }
		})

	const result = scanChartFolder(files, { includeMd5: true, includeBChart })
	const issues = result.folderIssues.map(i => i.folderIssue).join(',')
	const badChart = result.folderIssues.find(i => i.folderIssue === 'badChart')
	parentPort.postMessage({
		json: JSON.stringify(result),
		parsedJson: dumpParsedChart(files, result, parseChartFile),
		summary:
			`playable=${result.playable} chartIssues=${result.notesData?.chartIssues.length ?? '-'} folderIssues=[${issues}]` +
			(badChart ? ` badChart="${badChart.description}"` : ''),
	})
}

function dumpParsedChart(files, scanned, parseChartFile) {
	const extension = name => name.split('.').pop().toLowerCase()
	const hasChartName = name => name === 'notes.chart' || name === 'notes.mid'
	const chartFiles = files
		.filter(f => ['chart', 'mid'].includes(extension(f.fileName)))
		.map((f, index) => ({ f, index }))
		.sort((a, b) => hasChartName(b.f.fileName) - hasChartName(a.f.fileName) || (extension(b.f.fileName) === 'mid') - (extension(a.f.fileName) === 'mid') || a.index - b.index)
		.map(({ f }) => f)
	if (chartFiles.length === 0) return null
	const file = chartFiles[0]
	const format = extension(file.fileName) === 'mid' ? 'mid' : 'chart'
	// scanChartFolder passes the .ini metadata (all of whose properties are copied onto its result) or the defaults
	const keys = ['song_length', 'hopo_frequency', 'eighthnote_hopo', 'multiplier_note', 'sustain_cutoff_threshold', 'chord_snap_threshold', 'five_lane_drums', 'pro_drums']
	const modifiers = scanned.hopo_frequency !== undefined ? Object.fromEntries(keys.map(key => [key, scanned[key]])) : {}
	let parsed
	try {
		parsed = { ok: parseChartFile(file.data, format, modifiers) }
	} catch (err) {
		return JSON.stringify({ error: typeof err === 'string' ? err : err?.message ?? JSON.stringify(err) })
	}
	const phrase = ({ tick, length, msTime, msLength }) => ({ tick, length, msTime, msLength })
	for (const track of parsed.ok.trackData) {
		track.starPowerSections = track.starPowerSections.map(phrase)
		track.rejectedStarPowerSections = track.rejectedStarPowerSections.map(phrase)
		track.soloSections = track.soloSections.map(phrase)
	}
	return JSON.stringify(parsed)
}

function scanInWorker(folderPath, includeBChart) {
	return new Promise((resolve, reject) => {
		const worker = new Worker(new URL(import.meta.url), { workerData: { folderPath, includeBChart } })
		const timer = setTimeout(() => {
			worker.terminate()
			resolve(null)
		}, TIMEOUT_MS)
		worker.once('message', message => {
			clearTimeout(timer)
			worker.terminate()
			resolve(message)
		})
		worker.once('error', err => {
			clearTimeout(timer)
			reject(err)
		})
	})
}
