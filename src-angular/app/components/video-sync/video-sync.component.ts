/**
 * Bridge Video Sync Module - Component
 */

import { Component, OnInit, OnDestroy, inject, signal, effect, computed, untracked, DestroyRef } from '@angular/core'
import { FormsModule } from '@angular/forms'
import { DecimalPipe } from '@angular/common'
import { VideoSyncService } from '../../core/services/video-sync.service'
import { CatalogService } from '../../core/services/catalog.service'
import { NavigationEnd, Router, RouterLink } from '@angular/router'
import { filter } from 'rxjs'
import { takeUntilDestroyed } from '@angular/core/rxjs-interop'
import {
	YouTubeSearchResult,
	VideoDownloadProgress,
	ChartVideoMatch,
} from '../../../../src-shared/interfaces/video-sync.interface.js'
import { PageHeaderComponent } from '../shared/page-header/page-header.component'

interface VideoBatchReport {
	success: number
	failed: number
	skipped: number
	errors: Array<{ chartId: number; error: string; name: string }>
}

@Component({
	selector: 'app-video-sync',
	standalone: true,
	imports: [FormsModule, DecimalPipe, RouterLink, PageHeaderComponent],
	templateUrl: './video-sync.component.html',
	styles: `
		:host { display: flex; flex-direction: column; flex: 1 1 auto; min-height: 0; }

		/* Song list rows; the open chart gets a pointer into the detail pane, like the game's highlighted song. */
		.chart-row { content-visibility: auto; contain-intrinsic-size: auto 54px; }
		.chart-row > td:last-child { position: relative; }
		.chart-row.is-selected > td:last-child::after {
			content: '';
			position: absolute;
			right: 0;
			top: 50%;
			width: 0.4375rem;
			height: 0.875rem;
			transform: translateY(-50%);
			background: var(--color-primary);
			clip-path: polygon(0 0, 100% 50%, 0 100%);
		}

		/* The list's empty message is not a song, so it does not sit on a plate. */
		.data-table tbody tr.empty-row > td,
		.data-table tbody tr.empty-row:hover > td { background: transparent; }

		/* Notices: quiet wells for status, success and trouble. No side stripes. */
		.notice {
			padding: 0.5rem 0.75rem;
			border-radius: var(--radius-field);
			background: var(--well);
			border: 1px solid var(--hairline);
			font-size: 0.875rem;
			box-shadow: inset 0 1px 2px rgb(0 0 0 / 0.25);
		}
		.notice.is-good { border-color: color-mix(in oklab, var(--color-success) 30%, var(--hairline)); }
		.notice.is-trouble {
			border-color: color-mix(in oklab, var(--color-error) 40%, var(--hairline));
			background: color-mix(in oklab, var(--color-error) 6%, var(--well));
		}
		.failure-list { display: flex; flex-direction: column; }
		.failure-list > li { padding-block: 0.375rem; }
		.failure-list > li + li { border-top: 1px solid var(--hairline); }

		/* YouTube results: no outlines; the picked one is the lit band. */
		.result-row { border-radius: var(--radius-field); transition: background-color 150ms ease-out; }
		.result-row:hover { background: color-mix(in oklab, var(--color-base-content) 4.5%, transparent); }
		.result-row[aria-selected='true'] {
			background: linear-gradient(90deg, color-mix(in oklab, var(--color-primary) 26%, transparent), color-mix(in oklab, var(--color-primary) 9%, transparent) 55%, color-mix(in oklab, var(--color-primary) 4%, transparent));
		}
		.result-row[aria-selected='true']:hover {
			background: linear-gradient(90deg, color-mix(in oklab, var(--color-primary) 32%, transparent), color-mix(in oklab, var(--color-primary) 12%, transparent) 55%, color-mix(in oklab, var(--color-primary) 6%, transparent));
		}
		.thumb { position: relative; width: 8rem; aspect-ratio: 16 / 9; border-radius: 0.25rem; overflow: hidden; }
		.thumb-img {
			width: 100%;
			height: 100%;
			object-fit: cover;
			background: var(--well);
		}
		.thumb::after {
			content: '';
			position: absolute;
			inset: 0;
			border-radius: inherit;
			box-shadow: inset 0 0 0 1px var(--hairline);
			pointer-events: none;
		}
		.thumb-blank { background: var(--well); box-shadow: inset 0 0 0 1px var(--hairline); }
		.thumb-time {
			position: absolute;
			right: 0.25rem;
			bottom: 0.25rem;
			padding: 0.05rem 0.3rem;
			border-radius: 0.2rem;
			background: color-mix(in oklab, var(--color-base-300) 82%, transparent);
			color: var(--color-base-content);
			font-family: var(--font-menu);
			font-weight: 700;
			font-size: 0.6875rem;
			letter-spacing: 0.03em;
			line-height: 1.3;
		}

		/* Skeleton bars for loading rows. */
		.sk { height: 0.75rem; border-radius: 3px; background: color-mix(in oklab, var(--color-base-content) 8%, transparent); }

		/* The file picked for import, inside the empty state. */
		.picked-file {
			display: flex;
			flex-direction: column;
			align-self: stretch;
			gap: 0.2rem;
			margin-top: 0.25rem;
			padding: 0.5rem 0.75rem;
			border-radius: var(--radius-field);
			background: var(--well);
			border: 1px solid var(--hairline);
			text-align: left;
			color: var(--color-base-content);
		}

		/* The detail pane's action bar sits on a slightly sunk ledge. */
		.detail-foot {
			border-top: 1px solid var(--hairline);
			background: color-mix(in oklab, var(--well) 55%, transparent);
			box-shadow: inset 0 1px 0 var(--trim-lo);
		}
		/* Its row: captions sit over a control line. Everything on the control line (a sentence, the trim fields,
		   the primary button) is one height, so it all shares one centre line and one bottom edge. */
		.foot-row { display: flex; align-items: flex-end; gap: 0.75rem 1rem; }
		.foot-line { display: flex; align-items: center; min-width: 0; min-height: 2.5rem; }

		/* Tool status list and the "ways to add a video" list in the empty pane. */
		.tool-list {
			border-radius: var(--radius-field);
			background: var(--well);
			border: 1px solid var(--hairline);
		}
		/* The tool's name and its smaller state caption share one baseline; the gem has no text, so it centres. */
		.tool-list > li { display: flex; align-items: baseline; gap: 0.625rem; padding: 0.5rem 0.75rem; }
		.tool-list > li > .gem { align-self: center; }
		.tool-list > li + li { border-top: 1px solid var(--hairline); }
		.way {
			display: grid;
			grid-template-columns: 9rem 1fr;
			gap: 1rem;
			align-items: baseline;
			padding-block: 0.625rem;
			border-top: 1px solid var(--hairline);
		}
		.way:last-child { border-bottom: 1px solid var(--hairline); }
		.way > dt { display: flex; align-items: center; gap: 0.5rem; font-size: 0.875rem; }
		.way > dt > i { font-size: 1rem; opacity: 0.7; }
		.way > dd { color: color-mix(in oklab, var(--color-base-content) 72%, transparent); }

		/* Gem sizes: the shared .gem takes its footprint, and its place on a line of text, from --gem-size. */
		.gem.gem-sm { --gem-size: 0.5rem; }
		.gem.gem-lg { --gem-size: 1.75rem; }

		@media (prefers-reduced-motion: reduce) { .result-row { transition: none; } }
	`,
})
export class VideoSyncComponent implements OnInit, OnDestroy {
	private videoSyncService = inject(VideoSyncService)
	private catalogService = inject(CatalogService)
	private router = inject(Router)
	private destroyRef = inject(DestroyRef)

	// Tool status
	toolsAvailable = signal<{ ytDlp: boolean; ffmpeg: boolean } | null>(null)
	checkingTools = signal(true)

	// Charts without videos
	chartsMissingVideo = signal<ChartVideoMatch[]>([])
	filteredCharts = signal<ChartVideoMatch[]>([])
	loadingCharts = signal(false)

	// Filter/sort state
	filterQuery = signal('')
	filterArtist = signal('')
	sortField = signal<'artist' | 'name'>('artist')
	sortDirection = signal<'asc' | 'desc'>('asc')
	artistOptions = signal<string[]>([])

	// Currently selected chart
	selectedChart = signal<ChartVideoMatch | null>(null)

	// Search
	searchQuery = signal('')
	searchResults = signal<YouTubeSearchResult[]>([])
	isSearching = signal(false)
	searchError = signal<string | null>(null)
	searchSource = signal<'youtube' | 'url' | 'local'>('youtube')
	/** True once a search has run for the selected chart (so "no results" is not shown before the first search). */
	hasSearched = signal(false)

	// URL paste
	pasteUrl = signal('')

	// Local file import
	selectedLocalFile = signal<string | null>(null)

	// Download
	selectedVideo = signal<YouTubeSearchResult | null>(null)
	downloadProgress = signal<VideoDownloadProgress | null>(null)
	isDownloading = signal(false)
	downloadError = signal<string | null>(null)

	// Sync options for a YouTube download: cut seconds from the start (-ss) and stop at a timestamp (-to), via ffmpeg.
	trimStart = signal<number | null>(null)
	trimEnd = signal<number | null>(null)

	// The chart that last received a video, so it can be removed again.
	lastAdded = signal<{ chartId: number; chartName: string } | null>(null)
	confirmRemove = signal(false)
	removing = signal(false)
	removeError = signal<string | null>(null)

	// Multi-select and batch download
	checked = signal<Set<number>>(new Set())
	private lastCheckedIndex: number | null = null
	batchRunning = signal(false)
	batchTotal = signal(0)
	batchSettled = signal<Set<number>>(new Set())
	batchReport = signal<VideoBatchReport | null>(null)
	batchError = signal<string | null>(null)
	showBatchDetails = signal(false)
	failedIds = signal<Set<number>>(new Set())

	// View mode
	viewMode = signal<'list' | 'search'>('list')

	readonly checkedCharts = computed(() => {
		const ids = this.checked()
		return this.chartsMissingVideo().filter(c => ids.has(c.chartId))
	})

	readonly allVisibleChecked = computed(() => {
		const visible = this.filteredCharts()
		const ids = this.checked()
		return visible.length > 0 && visible.every(c => ids.has(c.chartId))
	})

	readonly missingTools = computed(() => {
		const tools = this.toolsAvailable()
		if (!tools) return [] as string[]
		const missing: string[] = []
		if (!tools.ytDlp) missing.push('yt-dlp')
		if (!tools.ffmpeg) missing.push('ffmpeg')
		return missing
	})

	readonly headerTitle = computed(() => this.selectedChart()?.chartName || 'Missing Video')

	/**
	 * The starburst count: the YouTube results for the open chart once a search has run, otherwise the charts
	 * without a video (hidden while the first load runs).
	 */
	readonly headerBadge = computed<number | undefined>(() => {
		if (this.selectedChart()) {
			const searched = this.searchSource() === 'youtube' && this.hasSearched() && !this.isSearching() && !this.searchError()
			return searched ? this.searchResults().length : undefined
		}
		if (this.loadingCharts() && this.chartsMissingVideo().length === 0) return undefined
		return this.chartsMissingVideo().length
	})

	readonly headerBadgeLabel = computed(() => {
		const one = this.headerBadge() === 1
		if (this.selectedChart()) return one ? 'video' : 'videos'
		return one ? 'chart' : 'charts'
	})

	/** Auto-download is the screen's one lit action only while no chart is open and the tools are in place. */
	readonly batchIsPrimary = computed(() => !this.selectedChart() && this.missingTools().length === 0)

	readonly headerProgress = computed<number | null | undefined>(() => {
		const progress = this.downloadProgress()
		const active = !!progress && (progress.phase === 'downloading' || progress.phase === 'converting')
		if (this.batchRunning()) {
			const total = this.batchTotal()
			if (!total) return null
			const partial = active ? progress!.percent / 100 : 0
			return Math.min(1, (this.batchSettled().size + partial) / total)
		}
		if (this.isDownloading() && progress) {
			// A local import reports 0% until it is done: sweep the tube instead of showing it empty.
			return progress.phase === 'converting' && !progress.percent ? null : Math.min(1, progress.percent / 100)
		}
		return undefined
	})

	readonly headerProgressLabel = computed(() => (this.batchRunning() ? 'Auto-download progress' : 'Video download progress'))

	/** The 1-based chart the batch is working on. */
	readonly batchPosition = computed(() => Math.min(this.batchSettled().size + 1, this.batchTotal()))

	/** Why the batch download is unavailable, or null when it can run. */
	readonly batchBlockedReason = computed(() => {
		if (this.isDownloading()) return 'Wait for the current download to finish'
		if (this.toolsAvailable() && !this.toolsAvailable()!.ytDlp) return 'Auto-download needs yt-dlp. Install it from the Tools tab.'
		return null
	})

	readonly skeletonRows = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]

	/** Why the main download action is unavailable, or null when it can run. */
	readonly downloadBlockedReason = computed(() => {
		if (this.batchRunning()) return 'Wait for the auto-download to finish'
		if (this.toolsAvailable() && !this.toolsAvailable()!.ytDlp) return 'yt-dlp is not installed. Install it from the Tools tab.'
		if (this.searchSource() === 'youtube' && !this.selectedVideo()) return 'Pick a video from the results first'
		if (this.searchSource() === 'url' && !this.pasteUrl().trim()) return 'Paste a video link first'
		return null
	})

	constructor() {
		// Subscribe to toolsAvailable
		effect(() => {
			const tools = this.videoSyncService.toolsAvailable()
			if (tools !== null) {
				this.toolsAvailable.set(tools)
				this.checkingTools.set(false)
			}
		})

		// Subscribe to downloadProgress
		effect(() => {
			const progress = this.videoSyncService.downloadProgress()
			this.downloadProgress.set(progress)
			const batch = untracked(() => this.batchRunning())

			// Count finished charts while a batch runs
			if (batch && progress?.chartId !== undefined && (progress.phase === 'complete' || progress.phase === 'error')) {
				const chartId = progress.chartId
				untracked(() => this.batchSettled.update(set => new Set(set).add(chartId)))
			}

			// Refresh chart list when download completes
			if (progress?.phase === 'complete') {
				this.loadChartsMissingVideo()
				this.catalogService.refreshCharts()
				this.catalogService.refreshStats()
			}

			// Handle download errors (batch errors are reported per chart when the batch ends)
			if (progress?.phase === 'error' && !batch) {
				this.downloadError.set(progress.message)
			}
		})

		// Subscribe to isDownloading
		effect(() => {
			this.isDownloading.set(this.videoSyncService.isDownloading())
		})
	}

	ngOnInit(): void {
		// Listen for navigation to this route (handles route reuse)
		this.router.events.pipe(
			filter(event => event instanceof NavigationEnd),
			takeUntilDestroyed(this.destroyRef)
		).subscribe((event: any) => {
			if (event.urlAfterRedirects === '/video-sync') {
				this.checkForPreselectedChart()
			}
		})

		// Initial load
		this.loadChartsMissingVideo().then(() => {
			// Check if we were navigated here with a pre-selected chart
			this.checkForPreselectedChart()
		})
	}

	ngOnDestroy(): void {
		// DestroyRef handles cleanup
	}

	private checkForPreselectedChart(): void {
		const stored = sessionStorage.getItem('selectedChartForVideo')
		if (stored) {
			sessionStorage.removeItem('selectedChartForVideo')
			try {
				const chartData = JSON.parse(stored)
				// Create a ChartVideoMatch from the stored data
				const chart: ChartVideoMatch = {
					chartId: chartData.id,
					chartName: chartData.name,
					chartArtist: chartData.artist,
					chartPath: chartData.path,
					songLength: chartData.songLength,
					suggestedQuery: `${chartData.artist} - ${chartData.name} official video`,
				}
				// Select this chart and go to search view
				this.selectChart(chart)
			} catch (err) {
				console.error('Failed to parse pre-selected chart:', err)
			}
		}
	}

	async loadChartsMissingVideo(): Promise<void> {
		this.loadingCharts.set(true)

		try {
			const charts = await this.videoSyncService.getChartsMissingVideo(10000)
			this.chartsMissingVideo.set(charts)
			this.buildArtistOptions()
			this.applyFilter()
		} catch (err) {
			console.error('Failed to load charts:', err)
		} finally {
			this.loadingCharts.set(false)
		}
	}

	buildArtistOptions(): void {
		const artists = new Set<string>()
		this.chartsMissingVideo().forEach(c => {
			if (c.chartArtist) artists.add(c.chartArtist)
		})
		this.artistOptions.set(Array.from(artists).sort((a, b) =>
			a.toLowerCase().localeCompare(b.toLowerCase())
		))
	}

	applyFilter(): void {
		let result = [...this.chartsMissingVideo()]

		// Text filter
		const query = this.filterQuery()
		if (query) {
			const queryLower = query.toLowerCase()
			result = result.filter(c =>
				c.chartName.toLowerCase().includes(queryLower) ||
				c.chartArtist.toLowerCase().includes(queryLower)
			)
		}

		// Artist filter
		const artistFilter = this.filterArtist()
		if (artistFilter) {
			result = result.filter(c => c.chartArtist === artistFilter)
		}

		// Sort
		const field = this.sortField()
		const direction = this.sortDirection()
		result.sort((a, b) => {
			const aVal = field === 'artist' ? a.chartArtist : a.chartName
			const bVal = field === 'artist' ? b.chartArtist : b.chartName
			const cmp = aVal.toLowerCase().localeCompare(bVal.toLowerCase())
			return direction === 'asc' ? cmp : -cmp
		})

		this.filteredCharts.set(result)
		this.lastCheckedIndex = null
	}

	toggleSortDirection(): void {
		this.sortDirection.set(this.sortDirection() === 'asc' ? 'desc' : 'asc')
		this.applyFilter()
	}

	clearFilters(): void {
		this.filterQuery.set('')
		this.filterArtist.set('')
		this.applyFilter()
	}

	selectChart(chart: ChartVideoMatch): void {
		// Clicking the open chart again keeps its search results
		if (this.selectedChart()?.chartId === chart.chartId) return

		this.selectedChart.set(chart)
		this.searchQuery.set(chart.suggestedQuery)
		this.searchResults.set([])
		this.selectedVideo.set(null)
		this.searchError.set(null)
		this.searchSource.set('youtube')
		this.pasteUrl.set('')
		this.selectedLocalFile.set(null)
		this.hasSearched.set(false)
		this.trimStart.set(null)
		this.trimEnd.set(null)
		this.viewMode.set('search')
	}

	getSourceName(source: string): string {
		const names: Record<string, string> = {
			'youtube': 'YouTube',
			'vimeo': 'Vimeo',
			'dailymotion': 'Dailymotion',
			'archive': 'Archive.org',
		}
		return names[source] || source
	}

	async search(): Promise<void> {
		const query = this.searchQuery()
		if (!query.trim()) return

		this.isSearching.set(true)
		this.searchError.set(null)
		this.searchResults.set([])
		this.selectedVideo.set(null)

		try {
			const results = await this.videoSyncService.searchVideos(query, 'youtube')
			this.searchResults.set(results)
		} catch (err) {
			this.searchError.set(`Search failed: ${err}`)
		} finally {
			this.isSearching.set(false)
			this.hasSearched.set(true)
		}
	}

	async downloadFromUrl(): Promise<void> {
		const chart = this.selectedChart()
		const url = this.pasteUrl()
		if (!chart || !url.trim() || this.batchRunning()) return

		this.downloadError.set(null)

		try {
			await this.videoSyncService.downloadFromUrl({
				chartId: chart.chartId,
				url: url.trim(),
				outputPath: chart.chartPath,
			})
			this.markAdded(chart)
			this.goBackToList()
		} catch (err) {
			console.error('Download failed:', err)
		}
	}

	async selectLocalFile(): Promise<void> {
		try {
			const filePath = await this.videoSyncService.selectVideoFile()
			if (filePath) {
				this.selectedLocalFile.set(filePath)
			}
		} catch (err) {
			this.searchError.set(`Failed to select file: ${err}`)
		}
	}

	async importLocalFile(): Promise<void> {
		const chart = this.selectedChart()
		const localFile = this.selectedLocalFile()
		if (!chart || !localFile) return

		this.downloadError.set(null)

		try {
			await this.videoSyncService.importLocalVideo({
				chartId: chart.chartId,
				sourcePath: localFile,
				outputPath: chart.chartPath,
			})
			this.markAdded(chart)
			this.goBackToList()
		} catch (err) {
			console.error('Import failed:', err)
			this.downloadError.set(`Import failed: ${err}`)
		}
	}

	selectVideo(video: YouTubeSearchResult): void {
		this.selectedVideo.set(video)
	}

	async downloadVideo(): Promise<void> {
		const chart = this.selectedChart()
		const video = this.selectedVideo()
		if (!chart || !video || this.batchRunning()) return

		// Clear any previous error
		this.downloadError.set(null)

		try {
			await this.videoSyncService.downloadVideo({
				chartId: chart.chartId,
				videoId: video.videoId,
				outputPath: chart.chartPath,
				trimStart: this.trimStart() || undefined,
				trimEnd: this.trimEnd() || undefined,
			})

			// Go back to list after successful download
			this.markAdded(chart)
			this.goBackToList()
		} catch (err) {
			console.error('Download failed:', err)
			// Error is already handled via downloadProgress subscription
		}
	}

	cancelDownload(): void {
		const video = this.selectedVideo()
		if (video) {
			this.videoSyncService.cancelDownload(video.videoId)
		} else if (this.searchSource() === 'url' && this.pasteUrl().trim()) {
			// A pasted-link download is cancelled by its URL
			this.videoSyncService.cancelDownload(this.pasteUrl().trim())
		}
	}

	goBackToList(): void {
		this.viewMode.set('list')
		this.selectedChart.set(null)
		this.selectedVideo.set(null)
		this.searchResults.set([])
		this.searchQuery.set('')
		this.searchError.set(null)
		this.downloadError.set(null)
		this.pasteUrl.set('')
		this.selectedLocalFile.set(null)
		this.searchSource.set('youtube')
		this.hasSearched.set(false)
	}

	formatDuration(seconds: number | null): string {
		if (!seconds) return '--:--'
		const mins = Math.floor(seconds / 60)
		const secs = Math.floor(seconds % 60)
		return `${mins}:${secs.toString().padStart(2, '0')}`
	}

	/** How a result's length compares with the chart's song, to help pick the version that lines up. */
	lengthNote(video: YouTubeSearchResult): { text: string; match: boolean } | null {
		const songMs = this.selectedChart()?.songLength
		if (!songMs || !video.durationSeconds) return null
		const diff = Math.round(video.durationSeconds - songMs / 1000)
		if (Math.abs(diff) <= 3) return { text: 'Same length as the chart', match: true }
		return { text: `${this.formatDuration(Math.abs(diff))} ${diff > 0 ? 'longer' : 'shorter'} than the chart`, match: false }
	}

	openYtDlpInstall(): void {
		window.electron.emit.openUrl('https://github.com/yt-dlp/yt-dlp#installation')
	}

	openFfmpegInstall(): void {
		window.electron.emit.openUrl('https://ffmpeg.org/download.html')
	}

	previewVideo(video: YouTubeSearchResult): void {
		window.electron.emit.openUrl(`https://www.youtube.com/watch?v=${video.videoId}`)
	}

	refreshTools(): void {
		this.checkingTools.set(true)
		this.videoSyncService.checkTools()
	}

	// ==================== Multi-select and batch ====================

	isChecked(chart: ChartVideoMatch): boolean {
		return this.checked().has(chart.chartId)
	}

	/** Checkbox click; shift-click checks or unchecks the range from the last clicked row. */
	onCheck(chart: ChartVideoMatch, index: number, event: MouseEvent): void {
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
	 * The row's status gem, or '' for none. Every row here is missing a video, so the plain "missing" state shows
	 * nothing; only a download in progress, a video just added and a failed auto-download get a gem.
	 */
	gemClass(chart: ChartVideoMatch): '' | 'gem-half' | 'gem-hit' | 'gem-error' {
		const progress = this.downloadProgress()
		if (progress?.chartId === chart.chartId) {
			if (progress.phase === 'downloading' || progress.phase === 'converting') return 'gem-half'
			if (progress.phase === 'complete') return 'gem-hit'
		}
		if (this.failedIds().has(chart.chartId)) return 'gem-error'
		return ''
	}

	gemLabel(chart: ChartVideoMatch): string {
		switch (this.gemClass(chart)) {
			case 'gem-half':
				return 'Downloading'
			case 'gem-hit':
				return 'Video added'
			case 'gem-error':
				return 'Auto-download failed'
			default:
				return ''
		}
	}

	/** Searches YouTube for every checked chart and downloads the first result into it. */
	async batchDownload(): Promise<void> {
		const charts = this.checkedCharts()
		if (charts.length === 0 || this.batchRunning() || this.isDownloading()) return

		const names = new Map(charts.map(c => [c.chartId, `${c.chartArtist} - ${c.chartName}`]))
		this.batchRunning.set(true)
		this.batchTotal.set(charts.length)
		this.batchSettled.set(new Set())
		this.batchReport.set(null)
		this.batchError.set(null)
		this.showBatchDetails.set(false)
		this.failedIds.set(new Set())

		try {
			const result = await window.electron.invoke.videoBatchDownload(charts.map(c => c.chartId))
			const errors = result.errors.map(e => ({ ...e, name: names.get(e.chartId) ?? `Chart ${e.chartId}` }))
			this.batchReport.set({ success: result.success, failed: result.failed, skipped: result.skipped, errors })
			const failed = new Set(errors.map(e => e.chartId))
			this.failedIds.set(failed)
			// Keep the failed charts ticked so a retry is one click away
			this.checked.set(failed)
		} catch (err) {
			this.batchError.set(`Auto-download stopped: ${err}`)
		} finally {
			this.batchRunning.set(false)
			this.lastCheckedIndex = null
			await this.loadChartsMissingVideo()
			this.catalogService.refreshCharts()
			this.catalogService.refreshStats()
		}
	}

	/** Stops the video the batch is downloading right now; the batch moves on to the next chart. */
	skipBatchItem(): void {
		const videoId = this.downloadProgress()?.videoId
		if (videoId) {
			this.videoSyncService.cancelDownload(videoId)
		}
	}

	dismissBatchReport(): void {
		this.batchReport.set(null)
		this.batchError.set(null)
		this.showBatchDetails.set(false)
	}

	// ==================== Remove the video just added ====================

	private markAdded(chart: ChartVideoMatch): void {
		this.lastAdded.set({ chartId: chart.chartId, chartName: chart.chartName })
		this.confirmRemove.set(false)
		this.removeError.set(null)
	}

	async removeLastVideo(): Promise<void> {
		const added = this.lastAdded()
		if (!added || this.removing()) return

		this.removing.set(true)
		this.removeError.set(null)
		try {
			const result = await window.electron.invoke.videoDeleteFromChart(added.chartId)
			if (result.success) {
				this.lastAdded.set(null)
				await this.loadChartsMissingVideo()
				this.catalogService.refreshCharts()
				this.catalogService.refreshStats()
			} else {
				this.removeError.set(result.error || 'The video could not be removed')
			}
		} catch (err) {
			this.removeError.set(`The video could not be removed: ${err}`)
		} finally {
			this.removing.set(false)
			this.confirmRemove.set(false)
		}
	}

	// Event handler methods for template two-way binding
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

	onSearchQueryChange(value: string): void {
		this.searchQuery.set(value)
	}

	onPasteUrlChange(value: string): void {
		this.pasteUrl.set(value)
	}

	onSearchSourceChange(value: 'youtube' | 'url' | 'local'): void {
		this.searchSource.set(value)
	}

	onTrimChange(which: 'start' | 'end', value: string): void {
		const seconds = parseFloat(value)
		const next = Number.isFinite(seconds) && seconds > 0 ? seconds : null
		if (which === 'start') this.trimStart.set(next)
		else this.trimEnd.set(next)
	}
}
