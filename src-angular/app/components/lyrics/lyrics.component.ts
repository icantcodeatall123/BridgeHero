/**
 * Bridge Lyrics Module - Angular Component
 */

import { Component, OnInit, ViewChild, ElementRef, OnDestroy, inject, signal, effect, computed, untracked, DestroyRef } from '@angular/core'
import { FormsModule } from '@angular/forms'
import { DecimalPipe } from '@angular/common'
import { RouterLink } from '@angular/router'
import { ChartLyricsMatch, LyricsSearchResult, LyricsDownloadProgress } from '../../../../src-shared/interfaces/lyrics.interface.js'
import { LyricsService } from '../../core/services/lyrics.service'
import { CatalogService } from '../../core/services/catalog.service'
import { PageHeaderComponent } from '../shared/page-header/page-header.component'

interface LyricLine {
	time: number  // ms
	text: string
}

@Component({
	selector: 'app-lyrics',
	standalone: true,
	imports: [FormsModule, DecimalPipe, RouterLink, PageHeaderComponent],
	templateUrl: './lyrics.component.html',
	styles: `
		:host { display: flex; flex-direction: column; flex: 1 1 auto; min-height: 0; }

		.hair-b { border-bottom: 1px solid var(--hairline); }
		.hair-t { border-top: 1px solid var(--hairline); }

		/* The list takes about a third of the window. A percentage lands between device pixels at most window widths,
		   which blurs the row plates' ends, so the width steps in 4px: whole pixels at 100, 125, 150, 175 and 200% scaling. */
		.list-panel { width: clamp(18rem, 32%, 25rem); width: round(down, clamp(18rem, 32%, 25rem), 4px); }

		.chart-row { content-visibility: auto; contain-intrinsic-size: auto 46px; }
		/* The open chart's band points into the work area, like the game's highlighted song. */
		.chart-row.is-selected > td:last-child { position: relative; }
		.chart-row.is-selected > td:last-child::after {
			content: '';
			position: absolute;
			right: 0;
			top: 50%;
			width: 6px;
			height: 12px;
			translate: 0 -50%;
			background: var(--color-primary);
			clip-path: polygon(0 0, 100% 50%, 0 100%);
		}

		/* Chart heading in the work area: menu letters, the song's own case. */
		.detail-title {
			font-family: var(--font-menu);
			font-weight: 700;
			font-size: 1.5rem;
			line-height: 1.1;
			letter-spacing: 0.01em;
		}

		/* Notices: a recessed plate with a state gem. Everything hangs from the top, so the gem and the buttons stay on
		   the first line when a long message wraps. */
		.notice {
			display: flex;
			align-items: flex-start;
			gap: 0.625rem;
			padding: 0.5rem 0.75rem;
			border-radius: var(--radius-box);
			background: var(--well);
			border: 1px solid var(--hairline);
			box-shadow: inset 0 1px 2px rgb(0 0 0 / 0.3);
			font-size: 0.875rem;
		}
		.notice.is-trouble { border-color: color-mix(in oklab, var(--color-error) 45%, transparent); }
		/* The first line is as tall as the notice's small buttons (1.5rem); the message and the gem centre on it. */
		.notice > span:not(.gem) { padding-block: calc((1.5rem - 1lh) / 2); }
		.notice > .gem { margin-top: calc((1.5rem - var(--gem-size)) / 2); }

		/* LRCLIB results: no outlines; the chosen one is a lit band pointing at the preview. */
		.result-row { position: relative; border-radius: calc(var(--radius-box) - 2px); transition: background-color 150ms ease-out; }
		.result-row:hover { background: color-mix(in oklab, var(--color-base-content) 5%, transparent); }
		.result-row[aria-selected='true'] {
			background: linear-gradient(90deg, color-mix(in oklab, var(--color-primary) 26%, transparent), color-mix(in oklab, var(--color-primary) 9%, transparent) 60%, color-mix(in oklab, var(--color-primary) 4%, transparent));
		}
		.result-row[aria-selected='true']::after {
			content: '';
			position: absolute;
			right: 0.5rem;
			top: 50%;
			width: 7px;
			height: 12px;
			translate: 0 -50%;
			background: var(--color-primary);
			clip-path: polygon(0 0, 100% 50%, 0 100%);
		}

		/* The preview lane: a recessed track where the lines scroll past like a vocal highway. */
		.lane {
			background: var(--well);
			border: 1px solid var(--hairline);
			border-radius: var(--radius-box);
			box-shadow: inset 0 1px 3px rgb(0 0 0 / 0.35), 0 1px 0 var(--trim-hi);
		}
		.clock {
			font-family: var(--font-menu);
			font-weight: 700;
			font-size: 1.25rem;
			line-height: 1;
			letter-spacing: 0.02em;
			font-variant-numeric: tabular-nums;
			transition: color 150ms ease-out;
		}
		.clock.is-live { color: var(--color-primary); }

		.line {
			border-radius: calc(var(--radius-box) - 4px);
			color: color-mix(in oklab, var(--color-base-content) 88%, transparent);
			transition: background-color 150ms ease-out, color 150ms ease-out;
		}
		.line:not(:disabled) { cursor: pointer; }
		.line:not(:disabled):hover { background: color-mix(in oklab, var(--color-base-content) 6%, transparent); }
		.line-time {
			border-radius: 999px;
			text-align: center;
			color: color-mix(in oklab, var(--color-base-content) 55%, transparent);
			transition: background-color 150ms ease-out, color 150ms ease-out;
		}
		.line.is-past { color: color-mix(in oklab, var(--color-base-content) 45%, transparent); }
		/* The line being sung: lit in the action colour, like the vocal highway's current phrase. */
		.line.is-current, .line.is-current:hover {
			background: linear-gradient(90deg, color-mix(in oklab, var(--color-primary) 30%, transparent), color-mix(in oklab, var(--color-primary) 10%, transparent) 60%, transparent);
			color: color-mix(in oklab, var(--color-primary) 78%, var(--color-base-content));
			font-weight: 700;
		}
		.line.is-current .line-time { background: var(--color-primary); color: var(--color-primary-content); }

		/* Results beside the preview once the work area is wide enough for both; stacked (results over preview) when it is
		   narrow. The single column is minmax(0, 1fr) so a long lyric line is cut with an ellipsis instead of widening it. */
		.work-grid {
			display: grid;
			height: 100%;
			gap: 0.75rem;
			grid-template-columns: minmax(0, 1fr);
			grid-template-rows: minmax(0, 2fr) minmax(0, 3fr);
		}
		@container (min-width: 48rem) {
			.work-grid { grid-template-columns: minmax(0, 5fr) minmax(0, 6fr); grid-template-rows: minmax(0, 1fr); }
		}

		/* How-to steps on the idle work area. */
		.idle-pane { padding: 1.5rem; }
		.steps { margin-top: 0.5rem; gap: 0.75rem; }
		.step-n {
			display: inline-grid;
			place-items: center;
			flex-shrink: 0;
			width: 1.5rem;
			height: 1.5rem;
			border-radius: 0.375rem;
			background: var(--well);
			box-shadow: inset 0 1px 2px rgb(0 0 0 / 0.4), 0 1px 0 var(--trim-hi);
			font-family: var(--font-menu);
			font-weight: 700;
			font-size: 0.8125rem;
		}

		.sk { height: 0.75rem; border-radius: 3px; background: color-mix(in oklab, var(--color-base-content) 8%, transparent); }

		/* Short windows (the 600px minimum): there is no height to stack two panes, so they go side by side as soon as
		   each can hold its controls; the idle steps tighten so all four show without scrolling. */
		@media (max-height: 760px) {
			@container (min-width: 32rem) {
				.work-grid { grid-template-columns: minmax(0, 5fr) minmax(0, 6fr); grid-template-rows: minmax(0, 1fr); }
			}
			.idle-pane { padding-block: 0.5rem; }
			.steps { margin-top: 0; gap: 0.5rem; }
		}

		@media (prefers-reduced-motion: reduce) { .result-row, .line, .line-time, .clock { transition: none; } }
	`,
})
export class LyricsComponent implements OnInit, OnDestroy {
	private lyricsService = inject(LyricsService)
	private catalogService = inject(CatalogService)
	private destroyRef = inject(DestroyRef)

	@ViewChild('audioPlayer') audioPlayerRef!: ElementRef<HTMLAudioElement>
	@ViewChild('linesBox') linesBoxRef?: ElementRef<HTMLElement>

	// Data
	chartsMissingLyrics = signal<ChartLyricsMatch[]>([])
	filteredCharts = signal<ChartLyricsMatch[]>([])
	searchResults = signal<LyricsSearchResult[]>([])

	// UI State
	isLoading = signal(false)
	isSearching = signal(false)
	isDownloading = signal(false)
	selectedChart = signal<ChartLyricsMatch | null>(null)
	selectedLyrics = signal<LyricsSearchResult | null>(null)
	progress = signal<LyricsDownloadProgress | null>(null)
	error = signal<string | null>(null)
	successMessage = signal<string | null>(null)

	// Search state
	searchArtist = signal('')
	searchTitle = signal('')
	/** True once a search has run for the selected chart. */
	hasSearched = signal(false)

	// Timing offset in milliseconds (positive = delay lyrics)
	offsetMs = signal(0)

	// Sync tool state
	showSyncTool = signal(false)
	audioSrc = signal<string | null>(null)
	isPlaying = signal(false)
	currentTime = signal(0)
	lyricsPreviewLines = signal<LyricLine[]>([])
	audioLoaded = signal(false)
	audioError = signal<string | null>(null)
	hasVocalsTrack = signal(false)
	detectedVocalStartMs = signal<number | null>(null)
	syncTargetTime = signal(0)  // Where in the audio the first lyric should appear (ms)
	maxSyncTime = signal(60000)  // Max slider value (60 seconds)
	offsetConfirmed = signal(false)
	loadingAudio = signal(false)
	private audioTimeInterval: any = null
	/** Bumped for every audio load and on close, so a stale load can't overwrite a newer chart's audio. */
	private audioRequest = 0

	// Expose Math for template
	Math = Math

	// Filter state
	filterQuery = signal('')
	filterArtist = signal('')
	sortField = signal<'artist' | 'name'>('artist')
	sortDirection = signal<'asc' | 'desc'>('asc')
	artistOptions = signal<string[]>([])

	// The chart that last received lyrics, so they can be removed again.
	lastAdded = signal<{ chartId: number; chartName: string } | null>(null)
	confirmRemove = signal(false)
	removing = signal(false)
	removeError = signal<string | null>(null)

	// Multi-select and batch
	checked = signal<Set<number>>(new Set())
	private lastCheckedIndex: number | null = null
	batchRunning = signal(false)
	batchTotal = signal(0)
	batchSettled = signal<Set<number>>(new Set())
	batchReport = signal<{ success: number; failed: number; skipped: number } | null>(null)
	failedIds = signal<Set<number>>(new Set())

	readonly skeletonRows = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]

	readonly checkedCharts = computed(() => {
		const ids = this.checked()
		return this.chartsMissingLyrics().filter(c => ids.has(c.chartId))
	})

	/** Batch only writes into .chart files; MIDI and .sng charts are skipped by the backend. */
	readonly eligibleChecked = computed(() => this.checkedCharts().filter(c => c.chartType === 'chart'))

	readonly allVisibleChecked = computed(() => {
		const visible = this.filteredCharts()
		const ids = this.checked()
		return visible.length > 0 && visible.every(c => ids.has(c.chartId))
	})

	/** The header sticker: how many charts still need lyrics (hidden until the first load lands). */
	readonly headerBadge = computed(() => {
		const count = this.chartsMissingLyrics().length
		return count === 0 && (this.isLoading() || this.error()) ? undefined : count
	})

	/** Share of the finished auto-add charts that failed, drawn red in the header tube. */
	readonly headerErrorShare = computed(() => {
		if (!this.batchRunning()) return 0
		const settled = this.batchSettled().size
		return settled ? this.failedIds().size / settled : 0
	})

	/** One lit action per screen: the open chart's "Add lyrics" wins; otherwise the batch auto-add is the primary. */
	readonly batchIsPrimary = computed(() => !this.selectedChart())

	readonly headerProgress = computed<number | null | undefined>(() => {
		const progress = this.progress()
		if (this.batchRunning()) {
			const total = this.batchTotal()
			if (!total) return null
			const partial = progress && progress.phase !== 'complete' && progress.phase !== 'error' ? progress.percent / 100 : 0
			return Math.min(1, (this.batchSettled().size + partial) / total)
		}
		if (this.isDownloading()) return progress ? Math.min(1, progress.percent / 100) : null
		return undefined
	})

	readonly batchPosition = computed(() => Math.min(this.batchSettled().size + 1, this.batchTotal()))

	readonly batchBlockedReason = computed(() => {
		if (this.isDownloading()) return 'Wait for the current lyrics to finish'
		if (this.eligibleChecked().length === 0) return 'Auto-add only writes into .chart files. Pick those charts one at a time instead.'
		return null
	})

	/** Why "Add lyrics" is unavailable, or null when it can run. */
	readonly addBlockedReason = computed(() => {
		if (this.batchRunning()) return 'Wait for auto-add to finish'
		const lyrics = this.selectedLyrics()
		if (!lyrics) return 'Pick a result first'
		if (!lyrics.syncedLyrics) return 'This result has no timing. Pick one marked synced.'
		return null
	})

	/** Index of the line being sung at the current playback position (with the offset applied), or -1. */
	readonly currentLineIndex = computed(() => {
		const lines = this.lyricsPreviewLines()
		if (!this.audioLoaded() || (!this.isPlaying() && this.currentTime() === 0)) return -1
		const lrcMs = this.currentTime() * 1000 - this.offsetMs()
		let index = -1
		for (let i = 0; i < lines.length; i++) {
			if (lines[i].time <= lrcMs) index = i
			else break
		}
		return index
	})

	constructor() {
		// Subscribe to progress signal from service
		effect(() => {
			const progress = this.lyricsService.progress()
			this.progress.set(progress)

			// Count finished charts while a batch runs
			if (progress && untracked(() => this.batchRunning()) && (progress.phase === 'complete' || progress.phase === 'error')) {
				untracked(() => {
					this.batchSettled.update(set => new Set(set).add(progress.chartId))
					if (progress.phase === 'error') this.failedIds.update(set => new Set(set).add(progress.chartId))
				})
			}
		})

		// Keep the line being sung in view while the preview plays
		effect(() => {
			const index = this.currentLineIndex()
			if (index < 0 || !this.isPlaying()) return
			const box = this.linesBoxRef?.nativeElement
			const line = box?.querySelector<HTMLElement>(`[data-line="${index}"]`)
			if (!box || !line) return
			const reduce = window.matchMedia?.('(prefers-reduced-motion: reduce)').matches
			box.scrollTo({ top: line.offsetTop - box.clientHeight / 2 + line.offsetHeight / 2, behavior: reduce ? 'auto' : 'smooth' })
		})
	}

	ngOnInit(): void {
		this.loadChartsMissingLyrics().then(() => {
			// Check if we were navigated here with a pre-selected chart
			this.checkForPreselectedChart()
		})
	}

	private checkForPreselectedChart(): void {
		const stored = sessionStorage.getItem('selectedChartForLyrics')
		if (stored) {
			sessionStorage.removeItem('selectedChartForLyrics')
			try {
				const chartData = JSON.parse(stored)
				// Create a ChartLyricsMatch from the stored data
				const chart: ChartLyricsMatch = {
					chartId: chartData.id,
					chartName: chartData.name,
					chartArtist: chartData.artist,
					chartAlbum: chartData.album,
					chartPath: chartData.path,
					chartType: chartData.chartType,
					songLength: null,
					suggestedQuery: `${chartData.artist} ${chartData.name}`,
				}
				// Select this chart
				this.selectChart(chart)
			} catch (err) {
				console.error('Failed to parse pre-selected chart:', err)
			}
		}
	}

	async loadChartsMissingLyrics(): Promise<void> {
		this.isLoading.set(true)
		this.error.set(null)

		try {
			const charts = await this.lyricsService.getChartsMissingLyrics()
			this.chartsMissingLyrics.set(charts)
			this.buildArtistOptions()
			this.applyFilter()
		} catch (err) {
			this.error.set(`Failed to load charts: ${err}`)
		} finally {
			this.isLoading.set(false)
		}
	}

	buildArtistOptions(): void {
		const artists = new Set<string>()
		for (const chart of this.chartsMissingLyrics()) {
			if (chart.chartArtist) {
				artists.add(chart.chartArtist)
			}
		}
		this.artistOptions.set(Array.from(artists).sort((a, b) =>
			a.toLowerCase().localeCompare(b.toLowerCase())
		))
	}

	applyFilter(): void {
		let filtered = [...this.chartsMissingLyrics()]

		// Text search
		const query = this.filterQuery()
		if (query) {
			const queryLower = query.toLowerCase()
			filtered = filtered.filter(c =>
				c.chartName.toLowerCase().includes(queryLower) ||
				c.chartArtist.toLowerCase().includes(queryLower)
			)
		}

		// Artist filter
		const artistFilter = this.filterArtist()
		if (artistFilter) {
			filtered = filtered.filter(c => c.chartArtist === artistFilter)
		}

		// Sort
		const field = this.sortField()
		const direction = this.sortDirection()
		filtered.sort((a, b) => {
			const aVal = field === 'artist' ? a.chartArtist : a.chartName
			const bVal = field === 'artist' ? b.chartArtist : b.chartName
			const cmp = aVal.toLowerCase().localeCompare(bVal.toLowerCase())
			return direction === 'asc' ? cmp : -cmp
		})

		this.filteredCharts.set(filtered)
		this.lastCheckedIndex = null
	}

	toggleSortDirection(): void {
		this.sortDirection.set(this.sortDirection() === 'asc' ? 'desc' : 'asc')
		this.applyFilter()
	}

	clearFilters(): void {
		this.filterQuery.set('')
		this.filterArtist.set('')
		this.sortField.set('artist')
		this.sortDirection.set('asc')
		this.applyFilter()
	}

	selectChart(chart: ChartLyricsMatch): void {
		// Clicking the open chart again keeps its search and preview
		if (this.selectedChart()?.chartId === chart.chartId) return

		// The audio belongs to the previous chart
		this.closeSyncTool()
		this.lyricsPreviewLines.set([])

		this.selectedChart.set(chart)
		this.searchResults.set([])
		this.selectedLyrics.set(null)
		this.error.set(null)
		this.successMessage.set(null)
		this.offsetMs.set(0)
		this.offsetConfirmed.set(false)
		this.syncTargetTime.set(0)
		this.hasSearched.set(false)

		// Pre-fill search fields
		this.searchArtist.set(chart.chartArtist)
		this.searchTitle.set(chart.chartName)
	}

	clearSelection(): void {
		this.closeSyncTool()
		this.lyricsPreviewLines.set([])
		this.selectedChart.set(null)
		this.searchResults.set([])
		this.selectedLyrics.set(null)
		this.searchArtist.set('')
		this.searchTitle.set('')
		this.error.set(null)
		this.successMessage.set(null)
		this.hasSearched.set(false)
	}

	async searchLyrics(): Promise<void> {
		const artist = this.searchArtist()
		const title = this.searchTitle()
		if (!artist.trim() && !title.trim()) {
			this.error.set('Please enter artist or title to search')
			return
		}

		this.isSearching.set(true)
		this.error.set(null)
		this.searchResults.set([])
		this.selectedLyrics.set(null)
		this.stopPreview()

		try {
			const results = await this.lyricsService.searchLyrics(artist.trim(), title.trim())
			this.searchResults.set(results)

			if (results.length === 0) {
				this.error.set('No synced lyrics found. Try different search terms.')
			}
		} catch (err) {
			this.error.set(`Search failed: ${err}`)
		} finally {
			this.isSearching.set(false)
			this.hasSearched.set(true)
		}
	}

	selectLyrics(lyrics: LyricsSearchResult): void {
		if (this.selectedLyrics()?.id === lyrics.id) return
		this.stopPreview()
		this.selectedLyrics.set(lyrics)
		this.offsetConfirmed.set(false)

		if (this.showSyncTool()) {
			// Audio for this chart is already loaded (or loading): just re-time against the new lyrics
			this.parseLyricsPreview()
			this.resetSyncTarget()
		} else {
			this.openSyncTool()
		}
	}

	previewLyrics(lyrics: LyricsSearchResult): void {
		// Open LRCLIB page
		window.electron.emit.openUrl(`https://lrclib.net/`)
	}

	async downloadLyrics(): Promise<void> {
		const chart = this.selectedChart()
		const lyrics = this.selectedLyrics()
		if (!chart || !lyrics || this.batchRunning()) return

		this.isDownloading.set(true)
		this.error.set(null)
		this.successMessage.set(null)
		this.stopPreview()

		try {
			const result = await this.lyricsService.downloadLyrics(
				chart.chartId,
				lyrics.id,
				chart.chartPath,
				chart.chartType,
				this.offsetMs()
			)

			if (result.success) {
				this.successMessage.set('Lyrics added to the chart')
				this.lastAdded.set({ chartId: chart.chartId, chartName: chart.chartName })
				this.confirmRemove.set(false)
				this.removeError.set(null)

				// Remove from list
				this.chartsMissingLyrics.update(charts =>
					charts.filter(c => c.chartId !== chart.chartId)
				)
				this.applyFilter()

				// Refresh catalog so Library tab shows updated status
				this.catalogService.refreshCharts()
				this.catalogService.refreshStats()

				// Reset offset for next chart
				this.offsetMs.set(0)

				// Clear selection after a moment (unless another chart was picked meanwhile)
				setTimeout(() => {
					if (this.selectedChart()?.chartId === chart.chartId) {
						this.clearSelection()
					}
				}, 1500)
			} else {
				this.error.set(result.error || 'Failed to add lyrics')
			}
		} catch (err) {
			this.error.set(`Download failed: ${err}`)
		} finally {
			this.isDownloading.set(false)
		}
	}

	formatDuration(ms: number | null): string {
		if (!ms) return '-'
		const seconds = Math.floor(ms / 1000)
		const mins = Math.floor(seconds / 60)
		const secs = seconds % 60
		return `${mins}:${secs.toString().padStart(2, '0')}`
	}

	formatLyricsDuration(seconds: number): string {
		const mins = Math.floor(seconds / 60)
		const secs = Math.floor(seconds % 60)
		return `${mins}:${secs.toString().padStart(2, '0')}`
	}

	/** How a result's length compares with the chart's song. */
	lengthNote(lyrics: LyricsSearchResult): { text: string; match: boolean } | null {
		const songMs = this.selectedChart()?.songLength
		if (!songMs || !lyrics.duration) return null
		const diff = Math.round(lyrics.duration - songMs / 1000)
		if (Math.abs(diff) <= 3) return { text: 'Same length as the chart', match: true }
		return { text: `${this.formatLyricsDuration(Math.abs(diff))} ${diff > 0 ? 'longer' : 'shorter'} than the chart`, match: false }
	}

	/** The file the lyrics are written into, in the player's words. */
	chartFileLabel(chart: ChartLyricsMatch): string {
		switch (chart.chartType) {
			case 'chart':
				return 'notes.chart'
			case 'mid':
				return 'notes.mid'
			case 'sng':
				return 'the .sng package'
			default:
				return 'the chart file'
		}
	}

	// Preview synced lyrics
	getLyricsPreview(syncedLyrics: string | null): string {
		if (!syncedLyrics) return 'No synced lyrics'
		const lines = syncedLyrics.split('\n').slice(0, 5)
		return lines.map(l => l.replace(/\[\d{2}:\d{2}[.:]\d{2,3}\]/g, '').trim()).filter(l => l).join(' / ')
	}

	dismissError(): void {
		this.error.set(null)
	}

	dismissSuccess(): void {
		this.successMessage.set(null)
	}

	// ==================== Sync Tool Methods ====================

	ngOnDestroy(): void {
		this.closeSyncTool()
	}

	async openSyncTool(): Promise<void> {
		const chart = this.selectedChart()
		const lyrics = this.selectedLyrics()
		if (!chart || !lyrics) return

		this.showSyncTool.set(true)
		this.currentTime.set(0)
		this.isPlaying.set(false)
		this.audioSrc.set(null)
		this.audioLoaded.set(false)
		this.audioError.set(null)
		this.hasVocalsTrack.set(false)
		this.detectedVocalStartMs.set(null)
		this.syncTargetTime.set(0)

		// Parse LRC to get first few lines for preview
		this.parseLyricsPreview()

		// Initialize syncTargetTime from first LRC line if no offset yet
		const previewLines = this.lyricsPreviewLines()
		if (previewLines.length > 0 && !this.offsetConfirmed()) {
			this.syncTargetTime.set(previewLines[0].time)
			this.updateOffsetFromSyncTarget()
		}

		// Find audio file in chart folder and load as data URL
		const request = ++this.audioRequest
		this.loadingAudio.set(true)
		try {
			const result = await this.lyricsService.getChartAudioPath(chart.chartPath)
			// The player may have moved on to another chart while the audio loaded
			if (request !== this.audioRequest) return
			if (result) {
				this.audioSrc.set(result.dataUrl)
				this.hasVocalsTrack.set(result.hasVocalsTrack)
				this.detectedVocalStartMs.set(result.vocalStartMs)

				console.log('Audio loaded:', {
					hasVocalsTrack: result.hasVocalsTrack,
					vocalStartMs: result.vocalStartMs,
					dataLength: result.dataUrl.length,
				})

				// Auto-set syncTargetTime if we detected vocal start
				if (result.vocalStartMs !== null) {
					this.syncTargetTime.set(result.vocalStartMs)
					this.updateOffsetFromSyncTarget()
				}
			} else {
				this.audioSrc.set(null)
				this.audioError.set('No audio file found in chart folder')
				console.log('No audio file found')
			}
		} catch (err) {
			if (request !== this.audioRequest) return
			console.error('Failed to get audio:', err)
			this.audioSrc.set(null)
			this.audioError.set(`Failed to load audio: ${err}`)
		} finally {
			if (request === this.audioRequest) this.loadingAudio.set(false)
		}
	}

	closeSyncTool(): void {
		this.audioRequest++
		this.showSyncTool.set(false)
		this.stopAudioTracking()

		// Stop and reset audio
		if (this.audioPlayerRef?.nativeElement) {
			this.audioPlayerRef.nativeElement.pause()
			this.audioPlayerRef.nativeElement.currentTime = 0
		}

		this.audioSrc.set(null)
		this.isPlaying.set(false)
		this.currentTime.set(0)
		this.audioLoaded.set(false)
		this.audioError.set(null)
		this.hasVocalsTrack.set(false)
		this.detectedVocalStartMs.set(null)
		this.loadingAudio.set(false)
		// Don't reset syncTargetTime - we need it for the confirmed display
	}

	onAudioLoaded(): void {
		this.audioLoaded.set(true)
		this.audioError.set(null)

		// Set max sync time based on audio duration (cap at 2 minutes)
		if (this.audioPlayerRef?.nativeElement) {
			const duration = this.audioPlayerRef.nativeElement.duration * 1000
			this.maxSyncTime.set(Math.min(duration, 120000))
		}

		console.log('Audio element loaded successfully')
	}

	onAudioError(event: Event): void {
		const audio = event.target as HTMLAudioElement
		this.audioLoaded.set(false)
		this.audioError.set(`Audio playback error: ${audio.error?.message || 'Unknown error'}`)
		console.error('Audio error:', audio.error)
	}

	onSyncTargetChange(value: number): void {
		this.syncTargetTime.set(value)
		this.updateOffsetFromSyncTarget()
	}

	updateOffsetFromSyncTarget(): void {
		const previewLines = this.lyricsPreviewLines()
		if (previewLines.length > 0) {
			const firstLrcTime = previewLines[0].time
			this.offsetMs.set(Math.round(this.syncTargetTime() - firstLrcTime))
		}
	}

	/** Sets the offset directly and moves the "first line at" point with it. */
	setOffsetMs(ms: number): void {
		const value = Math.round(ms)
		this.offsetMs.set(value)
		const lines = this.lyricsPreviewLines()
		if (lines.length > 0) {
			this.syncTargetTime.set(Math.max(0, lines[0].time + value))
		}
	}

	nudgeOffset(deltaMs: number): void {
		this.setOffsetMs(this.offsetMs() + deltaMs)
	}

	onOffsetSecondsChange(value: string): void {
		const seconds = parseFloat(value)
		this.setOffsetMs(Number.isFinite(seconds) ? seconds * 1000 : 0)
	}

	/** Back to the detected vocal start, or to LRCLIB's own timing when nothing was detected. */
	private resetSyncTarget(): void {
		const lines = this.lyricsPreviewLines()
		if (lines.length === 0) {
			this.syncTargetTime.set(0)
			this.offsetMs.set(0)
			return
		}
		this.syncTargetTime.set(this.detectedVocalStartMs() ?? lines[0].time)
		this.updateOffsetFromSyncTarget()
	}

	useDetectedTiming(): void {
		this.resetSyncTarget()
	}

	previewFromTarget(): void {
		if (!this.audioPlayerRef?.nativeElement || !this.audioLoaded()) return

		const audio = this.audioPlayerRef.nativeElement

		// Seek to slightly before the target time (0.5s before) so user can hear the lead-in
		const seekTime = Math.max(0, (this.syncTargetTime() / 1000) - 0.5)
		audio.currentTime = seekTime
		audio.play()
		this.isPlaying.set(true)
		this.startAudioTracking()
	}

	/** Plays from just before a line, with the current offset applied. */
	playFromLine(line: LyricLine): void {
		if (!this.audioPlayerRef?.nativeElement || !this.audioLoaded()) return

		const audio = this.audioPlayerRef.nativeElement
		audio.currentTime = Math.max(0, (line.time + this.offsetMs()) / 1000 - 0.5)
		audio.play()
		this.isPlaying.set(true)
		this.startAudioTracking()
	}

	stopPreview(): void {
		if (!this.audioPlayerRef?.nativeElement) return

		this.audioPlayerRef.nativeElement.pause()
		this.isPlaying.set(false)
		this.stopAudioTracking()
	}

	acceptSyncTiming(): void {
		this.offsetConfirmed.set(true)
		this.closeSyncTool()
		this.successMessage.set(`Timing set: First lyric will appear at ${this.formatTime(this.syncTargetTime() / 1000)}`)
	}

	parseLyricsPreview(): void {
		const lyrics = this.selectedLyrics()
		if (!lyrics?.syncedLyrics) {
			this.lyricsPreviewLines.set([])
			return
		}

		const lines: LyricLine[] = []
		const lrcLines = lyrics.syncedLyrics.split('\n')

		for (const line of lrcLines) {
			// Parse [mm:ss.xx] or [mm:ss:xx] format
			const match = line.match(/\[(\d{2}):(\d{2})[.:](\d{2,3})\](.*)/)
			if (match) {
				const mins = parseInt(match[1], 10)
				const secs = parseInt(match[2], 10)
				const ms = match[3].length === 2
					? parseInt(match[3], 10) * 10
					: parseInt(match[3], 10)
				const text = match[4].trim()

				if (text) {
					const time = (mins * 60 + secs) * 1000 + ms
					lines.push({ time, text })
				}
			}
		}

		this.lyricsPreviewLines.set(lines)
	}

	private startAudioTracking(): void {
		this.stopAudioTracking()
		this.audioTimeInterval = setInterval(() => {
			if (this.audioPlayerRef?.nativeElement) {
				this.currentTime.set(this.audioPlayerRef.nativeElement.currentTime)

				// Check if audio ended
				if (this.audioPlayerRef.nativeElement.ended) {
					this.isPlaying.set(false)
					this.stopAudioTracking()
				}
			}
		}, 100)
	}

	private stopAudioTracking(): void {
		if (this.audioTimeInterval) {
			clearInterval(this.audioTimeInterval)
			this.audioTimeInterval = null
		}
	}

	formatTime(seconds: number): string {
		const mins = Math.floor(seconds / 60)
		const secs = Math.floor(seconds % 60)
		const ms = Math.floor((seconds % 1) * 10)
		return `${mins}:${secs.toString().padStart(2, '0')}.${ms}`
	}

	/** Signed offset in seconds, e.g. "+1.20 s". */
	formatOffset(ms: number): string {
		const sign = ms > 0 ? '+' : ms < 0 ? '−' : ''
		return `${sign}${(Math.abs(ms) / 1000).toFixed(2)} s`
	}

	// ==================== Multi-select and batch ====================

	isChecked(chart: ChartLyricsMatch): boolean {
		return this.checked().has(chart.chartId)
	}

	/** Checkbox click; shift-click checks or unchecks the range from the last clicked row. */
	onCheck(chart: ChartLyricsMatch, index: number, event: MouseEvent): void {
		event.stopPropagation()
		const on = (event.target as HTMLInputElement).checked
		const next = new Set(this.checked())
		const rows = this.filteredCharts()
		if (event.shiftKey && this.lastCheckedIndex !== null && this.lastCheckedIndex < rows.length) {
			const [from, to] = [Math.min(this.lastCheckedIndex, index), Math.max(this.lastCheckedIndex, index)]
			for (let i = from; i <= to; i++) {
				if (on) next.add(rows[i].chartId)
				else next.delete(rows[i].chartId)
			}
		} else if (on) {
			next.add(chart.chartId)
		} else {
			next.delete(chart.chartId)
		}
		this.lastCheckedIndex = index
		this.checked.set(next)
	}

	setVisibleChecked(on: boolean): void {
		const next = new Set(this.checked())
		for (const chart of this.filteredCharts()) {
			if (on) next.add(chart.chartId)
			else next.delete(chart.chartId)
		}
		this.checked.set(next)
	}

	clearChecked(): void {
		this.checked.set(new Set())
		this.lastCheckedIndex = null
	}

	/**
	 * The row's state gem: in progress, failed, or done during an auto-add run. Every row in this list starts out
	 * missing lyrics, so that plain state shows no gem.
	 */
	gemClass(chart: ChartLyricsMatch): 'gem-half' | 'gem-error' | 'gem-hit' | null {
		const progress = this.progress()
		if (progress?.chartId === chart.chartId && progress.phase !== 'complete' && progress.phase !== 'error') return 'gem-half'
		if (this.failedIds().has(chart.chartId)) return 'gem-error'
		// Done charts stay listed until the run ends and the list reloads.
		if (this.batchRunning() && this.batchSettled().has(chart.chartId)) return 'gem-hit'
		return null
	}

	gemLabel(gem: 'gem-half' | 'gem-error' | 'gem-hit'): string {
		switch (gem) {
			case 'gem-half':
				return 'Adding lyrics'
			case 'gem-error':
				return 'Adding lyrics failed'
			case 'gem-hit':
				return 'Lyrics added'
		}
	}

	/** Writes the first LRCLIB match (no offset) into every checked .chart chart. */
	async batchDownload(): Promise<void> {
		const charts = this.checkedCharts()
		if (charts.length === 0 || this.batchRunning() || this.isDownloading()) return

		this.batchRunning.set(true)
		this.batchTotal.set(this.eligibleChecked().length)
		this.batchSettled.set(new Set())
		this.batchReport.set(null)
		this.failedIds.set(new Set())

		try {
			const result = await this.lyricsService.batchDownloadLyrics(charts.map(c => c.chartId))
			this.batchReport.set(result)
		} finally {
			this.batchRunning.set(false)
			this.lastCheckedIndex = null
			await this.loadChartsMissingLyrics()
			// Charts that got lyrics left the list; keep the rest ticked for another try
			this.checked.set(new Set(this.checkedCharts().map(c => c.chartId)))
			this.catalogService.refreshCharts()
			this.catalogService.refreshStats()
		}
	}

	dismissBatchReport(): void {
		this.batchReport.set(null)
	}

	// ==================== Remove the lyrics just added ====================

	async removeLastLyrics(): Promise<void> {
		const added = this.lastAdded()
		if (!added || this.removing()) return

		this.removing.set(true)
		this.removeError.set(null)
		try {
			const result = await window.electron.invoke.lyricsDelete(added.chartId)
			if (result.success) {
				this.lastAdded.set(null)
				await this.loadChartsMissingLyrics()
				this.catalogService.refreshCharts()
				this.catalogService.refreshStats()
			} else {
				this.removeError.set(result.error || 'The lyrics could not be removed')
			}
		} catch (err) {
			this.removeError.set(`The lyrics could not be removed: ${err}`)
		} finally {
			this.removing.set(false)
			this.confirmRemove.set(false)
		}
	}

	// Event handlers for template two-way binding
	onFilterQueryChange(value: string): void {
		this.filterQuery.set(value)
		this.applyFilter()
	}

	onFilterArtistChange(value: string): void {
		this.filterArtist.set(value)
		this.applyFilter()
	}

	onSortFieldChange(value: 'artist' | 'name'): void {
		this.sortField.set(value)
		this.applyFilter()
	}

	onSearchArtistChange(value: string): void {
		this.searchArtist.set(value)
	}

	onSearchTitleChange(value: string): void {
		this.searchTitle.set(value)
	}

	onOffsetMsChange(value: number): void {
		this.offsetMs.set(value)
	}
}
