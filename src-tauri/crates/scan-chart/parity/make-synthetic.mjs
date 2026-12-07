// Generates deterministic synthetic chart folders in `parity/corpus/synthetic-*` to exercise edge cases the
// (Chorus-normalized) real corpus doesn't: folder-level issues, .ini quirks, malformed/truncated/mutated
// .chart and .mid files, hand-built charts using every supported event, and unusual album art.
//
// Usage: node parity/make-synthetic.mjs   (after fetch-corpus.mjs; then run dump-expected.mjs)
//
// Audio files are replaced with tiny placeholder bytes (scan-chart never decodes audio).

import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const here = dirname(fileURLToPath(import.meta.url))
const corpusDir = join(here, 'corpus')
const corpus = JSON.parse(readFileSync(join(here, 'corpus.json'), 'utf8'))

// Deterministic PRNG (mulberry32)
let seed = 0x5ca9c4a7
function random() {
	seed |= 0
	seed = (seed + 0x6d2b79f5) | 0
	let t = Math.imul(seed ^ (seed >>> 15), 1 | seed)
	t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
	return ((t ^ (t >>> 14)) >>> 0) / 4294967296
}
const randomInt = max => Math.floor(random() * max)

// ---------- helpers ----------

function readFolder(md5) {
	const folder = join(corpusDir, md5)
	const files = new Map()
	for (const name of readdirSync(folder).sort()) {
		const isAudio = /\.(ogg|mp3|wav|opus)$/i.test(name)
		files.set(name, isAudio ? Buffer.from(`placeholder audio for ${name}`) : readFileSync(join(folder, name)))
	}
	return files
}

function writeFolder(name, files) {
	const folder = join(corpusDir, `synthetic-${name}`)
	rmSync(folder, { recursive: true, force: true })
	mkdirSync(folder, { recursive: true })
	for (const [fileName, data] of files) {
		writeFileSync(join(folder, fileName), data)
	}
	generated++
}
let generated = 0

function findSeed(predicate, label) {
	for (const entry of corpus) {
		const folder = join(corpusDir, entry.md5)
		if (!existsSync(folder)) continue
		const names = readdirSync(folder)
		if (predicate(entry, names)) return entry.md5
	}
	throw new Error(`No seed chart found for ${label}`)
}

const hasFile = name => (_, names) => names.includes(name)
const chartSeed = findSeed((e, n) => n.includes('notes.chart') && e.reason === '4-lane pro drums', '.chart pro drums')
const chartSeed2 = findSeed((e, n) => n.includes('notes.chart') && e.reason === 'very old', 'old .chart')
const ghlSeed = findSeed((e, n) => e.reason.startsWith('GHL') && (n.includes('notes.chart') || n.includes('notes.mid')), 'GHL')
const midSeed = findSeed((e, n) => n.includes('notes.mid') && e.reason === 'has issues', '.mid')
const midSeed2 = findSeed((e, n) => n.includes('notes.mid') && e.reason.startsWith('Harmonix'), 'Harmonix .mid')
const anySeed = findSeed(hasFile('song.ini'), 'any')

function chartFileName(files) {
	return files.has('notes.mid') ? 'notes.mid' : 'notes.chart'
}

function setIni(files, text, encoding = 'utf8') {
	files.set('song.ini', encode(text, encoding))
}

function encode(text, encoding) {
	if (encoding === 'utf16le') return Buffer.concat([Buffer.from([0xff, 0xfe]), Buffer.from(text, 'utf16le')])
	if (encoding === 'utf16be') {
		const le = Buffer.from(text, 'utf16le')
		for (let i = 0; i + 1 < le.length; i += 2) [le[i], le[i + 1]] = [le[i + 1], le[i]]
		return Buffer.concat([Buffer.from([0xfe, 0xff]), le])
	}
	if (encoding === 'utf8bom') return Buffer.concat([Buffer.from([0xef, 0xbb, 0xbf]), Buffer.from(text, 'utf8')])
	return Buffer.from(text, encoding)
}

function iniText(files) {
	return files.get('song.ini').toString('utf8')
}

function flipBytes(buffer, count, start = 0) {
	const copy = Buffer.from(buffer)
	for (let i = 0; i < count; i++) {
		const index = start + randomInt(copy.length - start)
		copy[index] = randomInt(256)
	}
	return copy
}

// ---------- folder-level variants ----------

{
	const files = readFolder(chartSeed)
	const chart = files.get('notes.chart')
	files.delete('notes.chart')
	files.set('Notes.chart', chart)
	files.set('backup.mid', Buffer.from('MThd'))
	const ini = files.get('song.ini')
	files.delete('song.ini')
	files.set('Song.INI', ini)
	files.set('extra.ini', Buffer.from('[song]\nname = Extra\n'))
	const album = files.get('album.jpg') ?? files.get('album.png')
	files.set('album.jpeg', album)
	files.set('album.png', album)
	files.set('Song.ogg', Buffer.from('x'))
	files.set('guitar.ogg', Buffer.from('x'))
	files.set('guitar.mp3', Buffer.from('x'))
	files.set('drums_5.ogg', Buffer.from('x'))
	files.set('video.mp4', Buffer.from('x'))
	files.set('video.webm', Buffer.from('x'))
	files.set('video.avi', Buffer.from('x'))
	writeFolder('folder-renamed-files', files)
}
{
	const files = readFolder(chartSeed2)
	files.delete('song.ini')
	writeFolder('folder-no-ini-chart', files)
}
{
	const files = readFolder(midSeed)
	files.delete('song.ini')
	writeFolder('folder-no-ini-mid', files)
}
{
	const files = readFolder(midSeed)
	for (const name of [...files.keys()]) if (/\.(ogg|mp3|wav|opus)$/i.test(name)) files.delete(name)
	files.set('preview.ogg', Buffer.from('x'))
	files.set('crowd.ogg', Buffer.from('x'))
	writeFolder('folder-no-audio', files)
}
{
	const files = readFolder(chartSeed)
	files.set('notes.mid', readFolder(midSeed).get('notes.mid'))
	writeFolder('folder-two-charts', files)
}
{
	const files = readFolder(chartSeed)
	files.set('other.ini', files.get('song.ini'))
	files.delete('song.ini')
	writeFolder('folder-only-other-ini', files)
}
{
	const files = new Map()
	files.set('readme.txt', Buffer.from('nothing here'))
	writeFolder('folder-empty', files)
}
{
	const files = readFolder(chartSeed)
	files.set('notes.chart', Buffer.alloc(0))
	writeFolder('folder-empty-chart', files)
}
{
	const files = readFolder(midSeed)
	files.set('notes.mid', Buffer.alloc(0))
	writeFolder('folder-empty-mid', files)
}

// ---------- album art variants ----------

function albumVariant(name, data, fileName = 'album.jpg') {
	const files = readFolder(anySeed)
	files.delete('album.jpg')
	files.delete('album.png')
	files.set(fileName, data)
	writeFolder(`album-${name}`, files)
}
{
	const seedFiles = readFolder(anySeed)
	const realAlbum = seedFiles.get('album.jpg') ?? seedFiles.get('album.png')
	albumVariant('random-bytes', Buffer.from(Array.from({ length: 300 }, () => randomInt(256))))
	albumVariant('truncated', realAlbum.subarray(0, 200))
	albumVariant('tiny-truncated', realAlbum.subarray(0, 3))
	albumVariant('png-named-jpg', pngImage(500, 500), 'album.jpg')
	albumVariant('png-1x1', pngImage(1, 1), 'album.png')
	albumVariant('gif', Buffer.from('GIF89a\x00\x02\xf4\x01\x00\x00\x00;', 'latin1'), 'album.png')
	albumVariant('webp-vp8x', webpImage(500, 512), 'album.jpg')
	albumVariant('webp-vp8', Buffer.from('RIFF\x0c\x00\x00\x00WEBPVP8 \x04\x00\x00\x00abcd', 'latin1'), 'album.jpg')
	albumVariant('tiff', Buffer.from('II\x2a\x00\x08\x00\x00\x00\x00\x00', 'latin1'), 'album.jpg')
	albumVariant('jpeg-exif-width', jpegImage(512, 512, { exifWidth: 640 }))
	albumVariant('jpeg-xmp-dimensions', jpegImage(500, 500, { xmp: '<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description rdf:about="" xmlns:tiff="http://ns.adobe.com/tiff/1.0/" tiff:ImageWidth="3000"><tiff:ImageHeight>2000</tiff:ImageHeight></rdf:Description></rdf:RDF></x:xmpmeta>' }))
	albumVariant('jpeg-progressive', jpegImage(512, 512, { progressive: true }))
	albumVariant('jpeg-no-sof', Buffer.from([0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10, ...Buffer.from('JFIF\0'), 1, 1, 0, 0, 1, 0, 1, 0, 0, 0xff, 0xd9, 0, 0, 0, 0]))
}

function pngImage(width, height) {
	const ihdr = Buffer.alloc(13)
	ihdr.writeUInt32BE(width, 0)
	ihdr.writeUInt32BE(height, 4)
	ihdr[8] = 8
	ihdr[9] = 2
	const chunk = (type, data) => {
		const length = Buffer.alloc(4)
		length.writeUInt32BE(data.length)
		return Buffer.concat([length, Buffer.from(type, 'latin1'), data, Buffer.alloc(4)])
	}
	return Buffer.concat([Buffer.from('\x89PNG\r\n\x1a\n', 'latin1'), chunk('IHDR', ihdr), chunk('IDAT', Buffer.from([1, 2, 3])), chunk('IEND', Buffer.alloc(0))])
}

function webpImage(width, height) {
	const vp8x = Buffer.alloc(10)
	vp8x.writeUIntLE(width - 1, 4, 3)
	vp8x.writeUIntLE(height - 1, 7, 3)
	const header = Buffer.from('VP8X\x0a\x00\x00\x00', 'latin1')
	const body = Buffer.concat([Buffer.from('WEBP', 'latin1'), header, vp8x])
	const size = Buffer.alloc(4)
	size.writeUInt32LE(body.length)
	return Buffer.concat([Buffer.from('RIFF', 'latin1'), size, body])
}

function jpegImage(height, width, { exifWidth, xmp, progressive } = {}) {
	const segment = (marker, payload) => {
		const header = Buffer.alloc(4)
		header.writeUInt16BE(marker, 0)
		header.writeUInt16BE(payload.length + 2, 2)
		return Buffer.concat([header, payload])
	}
	const parts = [Buffer.from([0xff, 0xd8])]
	parts.push(segment(0xffe0, Buffer.from([...Buffer.from('JFIF\0', 'latin1'), 1, 1, 0, 0, 1, 0, 1, 0, 0])))
	if (exifWidth !== undefined) {
		const tiff = Buffer.alloc(8 + 2 + 12 + 4)
		tiff.write('II', 0, 'latin1')
		tiff.writeUInt16LE(42, 2)
		tiff.writeUInt32LE(8, 4)
		tiff.writeUInt16LE(1, 8)
		tiff.writeUInt16LE(0x0100, 10)
		tiff.writeUInt16LE(4, 12)
		tiff.writeUInt32LE(1, 14)
		tiff.writeUInt32LE(exifWidth, 18)
		parts.push(segment(0xffe1, Buffer.concat([Buffer.from('Exif\0\0', 'latin1'), tiff])))
	}
	if (xmp !== undefined) {
		parts.push(segment(0xffe1, Buffer.concat([Buffer.from('http://ns.adobe.com/xap/1.0/\0', 'latin1'), Buffer.from(xmp, 'utf8')])))
	}
	const sof = Buffer.from([8, height >> 8, height & 0xff, width >> 8, width & 0xff, 3, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1])
	parts.push(segment(progressive ? 0xffc2 : 0xffc0, sof))
	parts.push(segment(0xffda, Buffer.from([1, 2, 3])))
	parts.push(Buffer.from([0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xd9]))
	return Buffer.concat(parts)
}

// ---------- .ini variants ----------

{
	const files = readFolder(chartSeed)
	const longBadLine = 'this line has no equals sign and is very long ' + '😀'.repeat(120) + ' end'
	setIni(
		files,
		[
			'; comment line',
			'orphan = before any section',
			'[song]',
			'name = <color=#AEFFFF>Styled</color> <b>Name</b>',
			'artist = -1',
			'album = 0',
			'genre =',
			'year = 0x7D0',
			'frets = Legacy <i>Charter</i>',
			'icon = LEGACY CHARTER',
			'diff_guitar = 2.5',
			'diff_bass = -0.4',
			'diff_drums = 1e1',
			'diff_keys = Infinity',
			'song_length = abc',
			'delay = 12.7ms',
			'hopofreq = 170',
			'star_power_note = 103',
			'pro_drums = True',
			'five_lane_drums = 1',
			'modchart = yes',
			'eighthnote_hopo = 0',
			'end_events = False',
			'preview_start_time =    -1',
			'track = 3',
			'playlist_track = 7.5',
			'video_start_time = -2500',
			'loading_phrase = Hello <br> world',
			'bad line 1',
			'[]',
			'[unclosed',
			longBadLine,
			'bad line 2',
			'bad line 3',
			'[SONG]',
			'name = ignored because lowercase song exists',
		].join('\r\n'),
		'utf16le',
	)
	writeFolder('ini-quirks-utf16le', files)
}
{
	const files = readFolder(midSeed)
	setIni(files, iniText(files).replace('[song]', '[Song]') + '\nmultiplier_note = 103\nsustain_cutoff_threshold = 100\nchord_snap_threshold = 30\n', 'utf8bom')
	writeFolder('ini-mid-multiplier-103', files)
}
{
	const files = readFolder(midSeed2)
	setIni(files, iniText(files).replace(/multiplier_note.*\n?/g, '') + '\nmultiplier_note = 116\neighthnote_hopo = 1\n', 'utf16be')
	writeFolder('ini-mid-multiplier-116', files)
}
{
	const files = readFolder(chartSeed2)
	setIni(files, iniText(files) + '\nhopo_frequency = 300\nchord_snap_threshold = 48\nsustain_cutoff_threshold = 200\nfive_lane_drums = True\n')
	writeFolder('ini-chart-modifiers', files)
}
{
	const files = readFolder(chartSeed2)
	setIni(files, '[other]\nname = no song section\n')
	writeFolder('ini-no-song-section', files)
}
{
	const files = readFolder(midSeed)
	setIni(files, '[song]\nname = Only Name\n__proto__ = x\nconstructor = y\n[__proto__]\npolluted = yes\n')
	writeFolder('ini-minimal', files)
}

// ---------- .chart mutations ----------

for (const [index, fraction] of [0.03, 0.3, 0.6, 0.97].entries()) {
	const files = readFolder(chartSeed)
	const chart = files.get('notes.chart')
	files.set('notes.chart', chart.subarray(0, Math.floor(chart.length * fraction)))
	writeFolder(`chart-truncated-${index}`, files)
}
for (let i = 0; i < 8; i++) {
	const files = readFolder(i % 2 ? chartSeed : chartSeed2)
	files.set('notes.chart', flipBytes(files.get('notes.chart'), 1 + i * 3))
	writeFolder(`chart-flipped-${i}`, files)
}
{
	// Shuffle lines inside every section (unsorted tempos, notes and phrases)
	const files = readFolder(chartSeed2)
	const text = files.get('notes.chart').toString('utf8')
	const shuffled = text.replace(/\{([^}]*)\}/g, (_, body) => {
		const lines = body.split('\n').filter(line => line.trim())
		for (let i = lines.length - 1; i > 0; i--) {
			const j = randomInt(i + 1)
			;[lines[i], lines[j]] = [lines[j], lines[i]]
		}
		return '{\n' + lines.join('\n') + '\n}'
	})
	files.set('notes.chart', Buffer.from(shuffled, 'utf8'))
	writeFolder('chart-shuffled', files)
}
{
	// Duplicate and overlap notes and star power
	const files = readFolder(chartSeed)
	const text = files.get('notes.chart').toString('utf8')
	const mutated = text.replace(/^(\s*)(\d+) = (N|S) (\d+) (\d+)\r?$/gm, (line, indent, tick, type, value, length) => {
		const r = random()
		if (r < 0.1) return `${line}\n${indent}${tick} = ${type} ${value} ${Number(length) + 37}`
		if (r < 0.15) return `${line}\n${indent}${Number(tick) + 5} = ${type} ${value} 0`
		return line
	})
	files.set('notes.chart', Buffer.from(mutated, 'utf8'))
	writeFolder('chart-duplicates', files)
}
{
	const files = readFolder(chartSeed2)
	const text = files.get('notes.chart').toString('utf8')
	files.set('notes.chart', Buffer.from(text.replace(/Resolution = \d+/, 'Resolution = 0x1E0'), 'utf8'))
	writeFolder('chart-hex-resolution', files)
}
{
	const files = readFolder(chartSeed2)
	const text = files.get('notes.chart').toString('utf8')
	files.set('notes.chart', Buffer.from(text.replace(/Resolution = \d+/, 'Resolution = 191.5'), 'utf8'))
	writeFolder('chart-fractional-resolution', files)
}
{
	const files = readFolder(chartSeed2)
	const text = files.get('notes.chart').toString('utf8')
	files.set('notes.chart', Buffer.from(text.replace(/Resolution = \d+\r?\n/, ''), 'utf8'))
	writeFolder('chart-no-resolution', files)
}
{
	const files = readFolder(chartSeed2)
	const text = files.get('notes.chart').toString('utf8')
	files.set('notes.chart', Buffer.from(text.replace(/\[SyncTrack\]\s*\{/, '[SyncTrack]\n{\n  0 = B 0'), 'utf8'))
	writeFolder('chart-zero-tempo', files)
}
{
	const files = readFolder(chartSeed2)
	const text = files.get('notes.chart').toString('utf8')
	files.set('notes.chart', encode(text, 'utf16le'))
	writeFolder('chart-utf16le', files)
}

// ---------- hand-built .chart ----------

function handmadeChart({ extraSync = '', extraEvents = '', tracks }) {
	return [
		'[Song]',
		'{',
		'  Name = "Handmade = Chart"',
		'  Artist = "Tester"',
		'  Charter = ""',
		'  Year = ", 2024"',
		'  Offset = 0.25',
		'  PreviewStart = 12.5',
		'  Difficulty = 4',
		'  Resolution = 192',
		'  Genre = "rock"',
		'}',
		'[SyncTrack]',
		'{',
		'  0 = TS 4',
		'  0 = B 120000',
		'  768 = TS 7 3',
		'  1000 = TS 4',
		'  1536 = B 87654',
		'  3072 = TS 6 3',
		'  5000000000 = B 140000',
		extraSync,
		'}',
		'[Events]',
		'{',
		'  0 = E "section Intro"',
		'  768 = E "[section verse 1]"',
		'  800 = E "prc_chorus"',
		'  900 = E "lyric hello"',
		'  2000 = E "[end]"',
		'  1500 = E "end"',
		'  1800 = E " coda "',
		extraEvents,
		'}',
		'[__proto__]',
		'{',
		'  0 = N 0 0',
		'}',
		'[UnknownSection]',
		'{',
		'  0 = N 0 0',
		'}',
		...tracks,
		'',
	].join('\r\n')
}

function track(name, lines) {
	return [`[${name}]`, '{', ...lines.map(l => `  ${l}`), '}'].join('\r\n')
}

{
	const guitarLines = []
	for (let i = 0; i < 80; i++) {
		const tick = i * 48
		guitarLines.push(`${tick} = N ${i % 5} ${i % 7 === 0 ? 30 : i % 11 === 0 ? 200 : 0}`)
		if (i % 4 === 1) guitarLines.push(`${tick} = N ${(i + 2) % 5} 0`)
		if (i % 9 === 0) guitarLines.push(`${tick} = N 5 0`)
		if (i % 13 === 0) guitarLines.push(`${tick} = N 6 0`)
		if (i % 17 === 0) guitarLines.push(`${tick} = N 7 50`)
	}
	guitarLines.push('5000 = N 0 0', '5000 = N 1 0', '5000 = N 2 0', '5000 = N 3 0', '5000 = N 4 0', '5003 = N 0 0')
	guitarLines.push('0 = S 2 300', '100 = S 2 50', '100 = S 2 500', '4000 = S 2 10', '3000 = S 65 100', '3000 = S 66 100', '3000 = S 65 50')
	guitarLines.push('48 = E solo', '96 = E solo', '200 = E soloend', '300 = E soloend', '4500 = E solo', '4600 = E soloend', '4700 = E solo')
	guitarLines.push('5000000001 = N 0 0', '4294967295 = N 1 0', '4294967294 = N 2 0')
	const hardLines = guitarLines.filter(l => !l.startsWith('50000') && !l.startsWith('4294'))
	const drumLines = []
	for (let i = 0; i < 70; i++) {
		const tick = i * 96
		drumLines.push(`${tick} = N ${i % 6} 0`)
		if (i % 3 === 0) drumLines.push(`${tick} = N 0 0`)
		if (i % 5 === 0) drumLines.push(`${tick} = N 32 0`)
		if (i % 4 === 0) drumLines.push(`${tick} = N 66 0`, `${tick} = N 67 0`, `${tick} = N 68 0`)
		if (i % 6 === 0) drumLines.push(`${tick} = N ${34 + (i % 5)} 0`)
		if (i % 7 === 0) drumLines.push(`${tick} = N ${40 + (i % 5)} 0`)
		if (i % 8 === 0) drumLines.push(`${tick} = N 2 0`, `${tick} = N 3 0`, `${tick} = N 4 0`)
	}
	drumLines.push('0 = E mix_3_drums0d', '960 = E [mix 3 drums0dnoflip]', '1920 = E mix_3_drums0', '2880 = E mix_3_drums0easy', '0 = E mix_0_drums0d')
	drumLines.push('480 = S 64 192', '2000 = S 64 100', '0 = S 2 1000', '1000 = S 65 500', '1000 = S 66 0', '7000 = S 2 100')
	const ghlLines = []
	for (let i = 0; i < 60; i++) {
		const tick = i * 64
		ghlLines.push(`${tick} = N ${i % 9} 0`)
		if (i % 3 === 0) ghlLines.push(`${tick} = N ${(i + 3) % 5} 0`)
		if (i % 5 === 0) ghlLines.push(`${tick} = N ${(i + 4) % 5} 0`, `${tick} = N 8 0`)
	}
	const files = readFolder(anySeed)
	files.delete('notes.mid')
	files.set(
		'notes.chart',
		Buffer.from(
			handmadeChart({
				tracks: [
					track('ExpertSingle', guitarLines),
					track('HardSingle', hardLines),
					track('MediumSingle', hardLines.slice(0, 40)),
					track('EasySingle', hardLines.filter((_, i) => i % 2 === 0)),
					track('HardDoubleBass', ['0 = N 0 0', '100 = N 1 0']),
					track('ExpertDrums', drumLines),
					track('EasyDrums', drumLines.filter((_, i) => i % 3 === 0)),
					track('ExpertGHLGuitar', ghlLines),
					track('HardGHLGuitar', ghlLines),
					track('MediumGHLGuitar', ghlLines.slice(10)),
					track('EasyGHLGuitar', ghlLines.slice(20)),
					track('ExpertKeyboard', []),
					track('ExpertDoubleRhythm', ['0 = E solo', '10 = E soloend']),
				],
			}),
			'utf8',
		),
	)
	setIni(files, '[song]\nname = Handmade\nartist = Tester\nalbum = A\ngenre = G\nyear = 2024\ncharter = Me\ndiff_drums = 3\ndiff_keys = 2\ndiff_vocals = 1\n')
	writeFolder('chart-handmade-features', files)

	const snapped = new Map(files)
	setIni(snapped, '[song]\nname = Snapped\nchord_snap_threshold = 60\nsustain_cutoff_threshold = 40\npro_drums = 1\n')
	writeFolder('chart-handmade-snapped', snapped)

	const noIni = new Map(files)
	noIni.delete('song.ini')
	writeFolder('chart-handmade-no-ini', noIni)
}
{
	const files = readFolder(anySeed)
	files.delete('notes.mid')
	files.set('notes.chart', Buffer.from('[Song]\n{\nResolution = 192\n}\n[Sync😀Track\n]\n{\n}\n', 'utf8'))
	writeFolder('chart-error-newline-in-section', files)
	files.set('notes.chart', Buffer.from('﻿[Song]\n{\nResolution = 192\n}\n}\n', 'utf8'))
	writeFolder('chart-error-stray-brace', files)
	files.set('notes.chart', Buffer.from('[Song]\n{\nResolution = 192\n}\n[SyncTrack]\n{\n0 = TS 0\n}\n', 'utf8'))
	writeFolder('chart-error-zero-numerator', files)
	files.set('notes.chart', Buffer.from('[Song]\n{\nResolution = 192\n}\n[SyncTrack]\n{\n0 = TS 4 1024\n0 = B 120000\n}\n[ExpertSingle]\n{\n0 = N 0 0\n}\n', 'utf8'))
	writeFolder('chart-huge-ts-exponent', files)
	files.set('notes.chart', Buffer.from('[Song]\n{\nResolution = 192\n}\n[SyncTrack]\n{\n0 = B 99999999999999999999999999999999\n}\n[ExpertSingle]\n{\n0 = N 0 0\n9 = N 1 0\n}\n', 'utf8'))
	writeFolder('chart-infinite-tempo', files)
	files.set('notes.chart', Buffer.from('[Song]\n{\nResolution = 192\n}\n[ExpertSingle]\n{\n}\n[ExpertDrums]\n{\n}\n', 'utf8'))
	writeFolder('chart-empty-tracks', files)
}

// ---------- .mid mutations ----------

for (const [index, fraction] of [0.02, 0.25, 0.5, 0.75, 0.995].entries()) {
	const files = readFolder(index % 2 ? midSeed : midSeed2)
	const mid = files.get('notes.mid')
	files.set('notes.mid', mid.subarray(0, Math.floor(mid.length * fraction)))
	writeFolder(`mid-truncated-${index}`, files)
}
for (let i = 0; i < 10; i++) {
	const files = readFolder(i % 2 ? midSeed : midSeed2)
	files.set('notes.mid', flipBytes(files.get('notes.mid'), 1 + i * 2, 14))
	writeFolder(`mid-flipped-${i}`, files)
}
{
	const files = readFolder(midSeed)
	const mid = Buffer.from(files.get('notes.mid'))
	mid.writeUInt16BE(0, 8)
	files.set('notes.mid', mid)
	writeFolder('mid-format-0', files)
	const smpte = Buffer.from(files.get('notes.mid'))
	smpte.writeUInt16BE(1, 8)
	smpte.writeUInt16BE(0xe250, 12)
	files.set('notes.mid', smpte)
	writeFolder('mid-smpte', files)
	const zeroTracks = Buffer.from(smpte)
	zeroTracks.writeUInt16BE(0x01e0, 12)
	zeroTracks.writeUInt16BE(0, 10)
	files.set('notes.mid', zeroTracks)
	writeFolder('mid-zero-tracks', files)
}
if (ghlSeed) {
	const files = readFolder(ghlSeed)
	const name = chartFileName(files)
	files.set(name, flipBytes(files.get(name), 4, name.endsWith('.mid') ? 14 : 0))
	writeFolder('ghl-flipped', files)
}

// ---------- hand-built .mid ----------

const varint = value => {
	const bytes = [value & 0x7f]
	while ((value >>= 7)) bytes.unshift((value & 0x7f) | 0x80)
	return bytes
}
const meta = (delta, type, data) => [...varint(delta), 0xff, type, ...varint(data.length), ...data]
const text = (delta, string, type = 0x01) => meta(delta, type, [...Buffer.from(string, 'latin1')])
const noteOn = (delta, note, velocity = 100, channel = 0) => [...varint(delta), 0x90 | channel, note, velocity]
const noteOff = (delta, note, channel = 0) => [...varint(delta), 0x80 | channel, note, 0]
const sysex = (delta, data) => [...varint(delta), 0xf0, ...varint(data.length), ...data]
const psSysex = (delta, difficulty, type, on) => sysex(delta, [0x50, 0x53, 0x00, 0x00, difficulty, type, on ? 1 : 0, 0xf7])
const endOfTrack = () => [0x00, 0xff, 0x2f, 0x00]
function chunk(id, bytes) {
	const header = Buffer.alloc(8)
	header.write(id, 0, 'latin1')
	header.writeUInt32BE(bytes.length, 4)
	return Buffer.concat([header, Buffer.from(bytes)])
}
function midiFile(tracks, { format = 1, ticksPerBeat = 480, omitEnd = false } = {}) {
	const header = Buffer.alloc(6)
	header.writeUInt16BE(format, 0)
	header.writeUInt16BE(tracks.length, 2)
	header.writeUInt16BE(ticksPerBeat, 4)
	return Buffer.concat([chunk('MThd', header), ...tracks.map((t, i) => chunk('MTrk', omitEnd && i === tracks.length - 1 ? t : [...t, ...endOfTrack()]))])
}
/** Builds a track from [absoluteTick, eventBytesWithoutDelta] pairs (sorted stably by tick). */
function timeline(name, events) {
	const sorted = events.map((e, i) => [...e, i]).sort((a, b) => a[0] - b[0] || a[2] - b[2])
	const bytes = name === null ? [] : text(0, name, 0x03)
	let last = 0
	for (const [tick, data] of sorted) {
		bytes.push(...varint(tick - last), ...data)
		last = tick
	}
	return bytes
}
const on = (note, velocity = 100, channel = 0) => [0x90 | channel, note, velocity]
const off = (note, channel = 0) => [0x80 | channel, note, 0]
const txt = string => [0xff, 0x01, ...varint(string.length), ...Buffer.from(string, 'latin1')]
const sx = data => [0xf0, ...varint(data.length), ...data]
const ps = (difficulty, type, isOn) => sx([0x50, 0x53, 0x00, 0x00, difficulty, type, isOn ? 1 : 0, 0xf7])
const note = (events, tick, length, number, velocity = 100, channel = 0) => {
	events.push([tick, on(number, velocity, channel)], [tick + length, off(number, channel)])
}

{
	const tempoTrack = timeline(null, [
		[0, [0xff, 0x51, 0x03, 0x07, 0xa1, 0x20]],
		[0, [0xff, 0x58, 0x04, 6, 3, 24, 8]],
		[1920, [0xff, 0x51, 0x03, 0x06, 0x1a, 0x80]],
		[2000, [0xff, 0x58, 0x02, 4, 2]],
		[5760, [0xff, 0x58, 0x04, 5, 4, 24, 8]],
		[7680, [0xff, 0x51, 0x03, 0x0f, 0x42, 0x40]],
	])

	const guitar = []
	guitar.push([0, txt('[ENHANCED_OPENS]')])
	for (let i = 0; i < 90; i++) {
		const tick = 240 + i * 120
		const fret = 95 + (i % 6)
		note(guitar, tick, i % 10 === 0 ? 400 : i % 7 === 0 ? 100 : 60, fret)
		note(guitar, tick, 60, 83 + (i % 5))
		note(guitar, tick, 60, 71 + (i % 5))
		note(guitar, tick, 60, 59 + (i % 5))
		if (i % 4 === 0) note(guitar, tick, 60, 96 + ((i + 2) % 5))
		if (i % 9 === 0) note(guitar, tick, 30, 101) // forceHopo
		if (i % 11 === 0) note(guitar, tick, 30, 102) // forceStrum
	}
	note(guitar, 1200, 900, 116) // star power
	note(guitar, 1300, 100, 116, 100, 1)
	note(guitar, 3000, 2000, 103) // solo
	note(guitar, 4000, 500, 104) // tap
	note(guitar, 6000, 400, 126, 25) // flex single (allowed on all)
	note(guitar, 6500, 400, 127, 45) // flex double (only medium+)
	note(guitar, 7000, 400, 126, 60)
	note(guitar, 7500, 400, 127, 10)
	guitar.push([5000, ps(0xff, 0x04, true)], [5600, ps(0xff, 0x04, false)])
	guitar.push([8000, ps(3, 0x01, true)], [8800, ps(3, 0x01, false)])
	guitar.push([9000, ps(2, 0x01, true)], [9500, ps(2, 0x01, false)])
	guitar.push([2400, on(97, 100, 2)], [2410, on(97, 100, 3)], [2450, off(97, 2)], [2460, off(97, 3)])
	guitar.push([2600, on(98, 0)]) // noteOn with velocity 0 is a noteOff

	const drums = []
	drums.push([0, txt('[ENABLE_CHART_DYNAMICS]')])
	drums.push([0, txt('[mix 3 drums0d]')], [3000, txt('[mix 3 drums0dnoflip]')], [6000, txt('[mix 3 drums0]')], [100, txt('[mix 2 drums0easy]')])
	for (let i = 0; i < 80; i++) {
		const tick = i * 120
		note(drums, tick, 10, 96 + (i % 6), i % 5 === 0 ? 1 : i % 7 === 0 ? 127 : 90)
		note(drums, tick, 10, 84 + ((i + 1) % 6))
		note(drums, tick, 10, 72 + ((i + 2) % 6))
		note(drums, tick, 10, 60 + ((i + 3) % 6))
		if (i % 3 === 0) note(drums, tick, 10, 95)
		if (i % 4 === 0) note(drums, tick, 10, 98, 127)
	}
	note(drums, 0, 2000, 110)
	note(drums, 2400, 1200, 111)
	note(drums, 4800, 2400, 112)
	note(drums, 600, 600, 109)
	note(drums, 1000, 1000, 120)
	note(drums, 7000, 1000, 120)
	note(drums, 0, 5000, 116)
	note(drums, 2000, 300, 126, 50)
	note(drums, 2500, 300, 127, 22)

	const ghl = []
	for (let i = 0; i < 40; i++) {
		const tick = i * 120
		note(ghl, tick, 60, 94 + (i % 9))
		note(ghl, tick, 60, 82 + ((i + 1) % 7))
		if (i % 3 === 0) note(ghl, tick, 60, 95 + ((i + 2) % 6))
	}
	note(ghl, 0, 4000, 103)
	note(ghl, 1000, 500, 103)

	const bassLegacy = []
	for (let i = 0; i < 30; i++) note(bassLegacy, i * 240, 100, 95 + (i % 5))
	note(bassLegacy, 0, 1000, 103)
	note(bassLegacy, 2000, 1000, 103)

	const vocals = [[0, [0xff, 0x05, 0x03, ...Buffer.from('la-')]], [100, on(60)], [200, off(60)], [300, on(20)], [400, off(20)]]
	const events = [[0, txt('[section intro]')], [960, txt('[prc_verse_1]')], [1000, txt('section chorus')], [1200, txt('[coda]')], [9000, txt('[end]')], [9500, txt('end')], [500, txt('[music_start]')]]

	const tracks = [
		tempoTrack,
		timeline('PART GUITAR', guitar),
		timeline('PART DRUMS', drums),
		timeline('PART GUITAR GHL', ghl),
		timeline('PART BASS', bassLegacy),
		timeline('PART BASS', bassLegacy.slice(0, 20)),
		timeline('T1 GEMS', bassLegacy),
		timeline('PART VOCALS', vocals),
		timeline('EVENTS', events),
		timeline('PART KEYS', []),
		[...text(0, 'NOT A TRACK', 0x03), ...noteOn(0, 96), ...noteOff(10, 96)],
		[...noteOn(0, 96), ...text(5, 'PART RHYTHM', 0x03)],
	]
	const files = readFolder(anySeed)
	files.delete('notes.chart')
	files.set('notes.mid', midiFile(tracks))
	setIni(files, '[song]\nname = Handmade MIDI\nartist = Tester\nalbum = A\ngenre = G\nyear = 2024\ncharter = Me\ndiff_guitar = 3\ndiff_guitarghl = 2\n')
	writeFolder('mid-handmade-features', files)

	const five = new Map(files)
	setIni(five, '[song]\nname = Five lane\nfive_lane_drums = True\nmultiplier_note = 103\n')
	writeFolder('mid-handmade-five-lane', five)

	const snapped = new Map(files)
	setIni(snapped, '[song]\nname = Snapped\nchord_snap_threshold = 200\nhopo_frequency = 1000\n')
	writeFolder('mid-handmade-snapped', snapped)

	// Invalid Phase Shift sysex difficulty byte (the JS throws a TypeError)
	const badSysex = new Map(files)
	badSysex.set('notes.mid', midiFile([tempoTrack, timeline('PART GUITAR', [[0, on(96)], [10, off(96)], [20, ps(5, 0x04, true)]])]))
	writeFolder('mid-handmade-bad-sysex', badSysex)

	// Truncated events: a noteOn without velocity and a time signature without data at the end of chunks
	const truncated = new Map(files)
	truncated.set(
		'notes.mid',
		Buffer.concat([
			chunk('MThd', Buffer.from([0, 1, 0, 2, 0x01, 0xe0])),
			chunk('MTrk', [...meta(0, 0x51, [0x07, 0xa1, 0x20]), 0x00, 0xff, 0x58, 0x04]),
			chunk('MTrk', [...text(0, 'PART GUITAR', 0x03), ...noteOn(0, 96), ...noteOff(100, 96), ...noteOn(10, 97), ...noteOff(100, 97), 0x00, 0x90, 98]),
		]),
	)
	writeFolder('mid-handmade-truncated-events', truncated)

	// Running status before any status byte, unknown system byte, bad meta lengths
	const errors = [
		['running-status', [0x00, 0x40, 0x10]],
		['bad-system-byte', [0x00, 0xf4]],
		['bad-tempo-length', [0x00, 0xff, 0x51, 0x02, 0, 0]],
		['bad-end-length', [0x00, 0xff, 0x2f, 0x01, 0]],
	]
	for (const [name, bytes] of errors) {
		const variant = new Map(files)
		variant.set('notes.mid', Buffer.concat([chunk('MThd', Buffer.from([0, 1, 0, 1, 0x01, 0xe0])), chunk('MTrk', bytes)]))
		writeFolder(`mid-error-${name}`, variant)
	}
	const wrongChunk = new Map(files)
	wrongChunk.set('notes.mid', Buffer.concat([chunk('MThd', Buffer.from([0, 1, 0, 2, 0x01, 0xe0])), chunk('MTrk', endOfTrack()), chunk('XTrk', [1, 2])]))
	writeFolder('mid-error-wrong-chunk-id', wrongChunk)
	const shortHeader = new Map(files)
	shortHeader.set('notes.mid', chunk('MThd', Buffer.from([0, 1, 0])))
	writeFolder('mid-error-short-header', shortHeader)
}

// ---------- HOPO threshold boundaries ----------

{
	// .chart: threshold is floor(65 / 192 * resolution) = 65 at 192 ticks per beat
	const lines = []
	let tick = 0
	for (let i = 0; i < 60; i++) {
		lines.push(`${tick} = N ${i % 5} 0`)
		if (i % 6 === 3) lines.push(`${tick} = N ${(i + 1) % 5} 0`)
		tick += [64, 65, 66][i % 3]
	}
	const files = readFolder(anySeed)
	files.delete('notes.mid')
	files.set('notes.chart', Buffer.from(handmadeChart({ tracks: [track('ExpertSingle', lines), track('ExpertDoubleBass', lines)] }), 'utf8'))
	writeFolder('chart-hopo-boundaries', files)
	const eighth = new Map(files)
	setIni(eighth, '[song]\nname = eighth\neighthnote_hopo = True\n')
	writeFolder('chart-hopo-boundaries-eighthnote', eighth)
}
{
	// .mid: threshold is floor(1 + resolution / 3) = 161 at 480 ticks per beat
	const guitar = []
	let tick = 0
	for (let i = 0; i < 60; i++) {
		note(guitar, tick, 30, 96 + (i % 5))
		if (i % 6 === 3) note(guitar, tick, 30, 96 + ((i + 1) % 5))
		if (i % 10 === 5) note(guitar, tick, 30, 96 + ((i + 2) % 5))
		tick += [160, 161, 162][i % 3]
	}
	const files = readFolder(anySeed)
	files.delete('notes.chart')
	const tempo = timeline(null, [[0, [0xff, 0x51, 0x03, 0x07, 0xa1, 0x20]]])
	files.set('notes.mid', midiFile([tempo, timeline('PART GUITAR', guitar), timeline('PART RHYTHM', guitar)]))
	setIni(files, '[song]\nname = hopo\n')
	writeFolder('mid-hopo-boundaries', files)
	const eighth = new Map(files)
	setIni(eighth, '[song]\nname = eighth\neighthnote_hopo = 1\n')
	writeFolder('mid-hopo-boundaries-eighthnote', eighth)

	// Folders ending in "-bchart" are dumped with `includeBChart: true`
	writeFolder('mid-hopo-boundaries-bchart', files)
}
{
	const files = readFolder(chartSeed)
	writeFolder('real-chart-bchart', files)
}

console.log(`Generated ${generated} synthetic chart folders in ${corpusDir}`)
