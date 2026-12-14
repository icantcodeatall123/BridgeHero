/**
 * Bridge Art Studio Module - Component
 */

import { Component, OnInit, inject, signal, computed, effect, linkedSignal, untracked } from '@angular/core'
import { FormsModule } from '@angular/forms'
import { ArtStudioService } from '../../core/services/art-studio.service'
import { CatalogService } from '../../core/services/catalog.service'
import { PageHeaderComponent } from '../shared/page-header/page-header.component'
import { rangeKeys, withKeys } from '../../core/range-select'
import {
	AlbumArtResult,
	ArtDownloadProgress,
	ChartArtMatch,
} from '../../../../src-shared/interfaces/art-studio.interface.js'

/** Asset (album art / backgrounds) x scope (missing / all charts). */
type ViewMode = 'albumArt' | 'backgrounds' | 'browseAll' | 'browseBackgrounds'
type BatchJob = 'fetchArt' | 'generate' | 'regenerate' | 'delete'

/** Rows rendered at once in the chart list; "Show more" adds another page. */
const LIST_PAGE = 400

const SOURCE_LABELS: Record<AlbumArtResult['source'], string> = {
	itunes: 'iTunes',
	lastfm: 'Last.fm',
	musicbrainz: 'MusicBrainz',
	spotify: 'Spotify',
}

@Component({
	selector: 'app-art-studio',
	standalone: true,
	imports: [FormsModule, PageHeaderComponent],
	templateUrl: './art-studio.component.html',
	host: { class: 'flex flex-col flex-1 min-h-0' },
	styles: `
		/* Asset switch on top of the list plate: menu capitals, the chosen one sits on a lit bar. */
		.asset-tabs { display: flex; box-shadow: inset 0 -1px 0 var(--hairline); }
		/* Equal padding above and below: the capitals sit on the tab's centre line, like the title bar's tabs. */
		.asset-tab {
			position: relative; flex: 1 1 0; padding: 0.65rem 0.5rem;
			font-family: var(--font-menu); font-size: 0.9375rem; font-weight: 700; text-transform: uppercase; letter-spacing: 0.06em;
			color: color-mix(in oklab, var(--color-base-content) 55%, transparent);
			transition: color 150ms ease-out;
		}
		.asset-tab:hover { color: color-mix(in oklab, var(--color-base-content) 88%, transparent); }
		.asset-tab.is-active { color: var(--color-base-content); }
		.asset-tab::after {
			content: ''; position: absolute; left: 1.25rem; right: 1.25rem; bottom: 0; height: 3px; border-radius: 3px 3px 0 0;
			background: linear-gradient(90deg, transparent, var(--color-primary) 20%, var(--color-primary) 80%, transparent);
			transform: scaleX(0); transition: transform 200ms var(--ease-out-expo);
		}
		.asset-tab.is-active::after { transform: scaleX(1); }

		/* The song list: title (shared .song-title) over artist, and the lit band points into the detail plate. */
		.chart-list td { padding: 0.375rem 0.5rem; }
		.chart-list th { padding: 0.4rem 0.5rem; }
		.song-artist { font-size: 0.8125rem; line-height: 1.3; }
		.chart-list tbody tr.is-selected > td:last-child { position: relative; }
		.chart-list tbody tr.is-selected > td:last-child::after {
			content: ''; position: absolute; right: 0; top: 50%; translate: 0 -50%;
			border-block: 6px solid transparent; border-left: 6px solid var(--color-primary);
		}
		.list-foot { box-shadow: inset 0 1px 0 var(--hairline); }

		/* Detail plate: the album art is the hero, lit by a wash of its own colours.
		   The art column is never narrower than its caption line (gem, "Album art", Delete art) needs, so that line stays one line. */
		.spot {
			position: relative; isolation: isolate; overflow: hidden;
			display: grid; grid-template-columns: clamp(11.5rem, 26%, 17rem) minmax(0, 1fr); gap: 1.25rem 1.5rem;
			padding: 1.25rem 1.25rem 0.75rem;
		}
		.spot-wash {
			position: absolute; top: -15%; left: -10%; width: 120%; height: 130%; max-width: none; z-index: -1; object-fit: cover;
			filter: blur(56px) saturate(1.6); opacity: 0.45; pointer-events: none;
			-webkit-mask-image: linear-gradient(to bottom, black 35%, transparent 92%); mask-image: linear-gradient(to bottom, black 35%, transparent 92%);
		}
		/* The opened song's name: the shared .song-title voice at hero size, as on Browse, Video and Lyrics. */
		.spot-title { font-size: 1.75rem; line-height: 1.1; letter-spacing: 0.005em; text-shadow: 0 1px 0 color-mix(in oklab, var(--color-base-100) 45%, transparent); }
		.spot-art { box-shadow: 0 1px 0 var(--trim-hi), 0 18px 36px -14px rgb(0 0 0 / 0.75); }
		.art-well { position: relative; overflow: hidden; background: var(--well); border-radius: var(--radius-field); }
		.art-well::after, .art-tile::after {
			content: ''; position: absolute; inset: 0; border-radius: inherit; pointer-events: none;
			box-shadow: inset 0 0 0 1px color-mix(in oklab, var(--color-base-content) 12%, transparent);
			transition: box-shadow 150ms ease-out;
		}
		.art-empty {
			position: absolute; inset: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 0.5rem;
			padding: 0.75rem; text-align: center; font-size: 0.8125rem;
			color: color-mix(in oklab, var(--color-base-content) 50%, transparent);
		}
		.size-chip {
			position: absolute; right: 0.4rem; bottom: 0.4rem; padding: 0.05rem 0.4rem; border-radius: 999px;
			font-size: 0.6875rem; line-height: 1.4; color: var(--color-base-content);
			background: color-mix(in oklab, var(--color-base-300) 80%, transparent);
		}
		.asset-caption { display: flex; align-items: center; gap: 0.4rem; min-height: 1.5rem; flex-wrap: wrap; }
		.asset-label {
			font-family: var(--font-menu); font-size: 0.8125rem; font-weight: 700; text-transform: uppercase; letter-spacing: 0.06em;
			color: color-mix(in oklab, var(--color-base-content) 72%, transparent);
		}
		/* Background preview: the picture over its caption. Beside it the blur and the generate button stand on the
		   picture's bottom edge, which is the album art's bottom edge too; in a narrow plate they go under the caption. */
		.spot-side { container-type: inline-size; }
		.bg-block { display: grid; grid-template-columns: minmax(0, 14rem); gap: 0.5rem 1.25rem; }
		.bg-actions { display: flex; flex-direction: column; align-items: flex-start; gap: 0.625rem; margin-top: 0.25rem; }
		@container (min-width: 27.25rem) {
			.bg-block { grid-template-columns: 14rem minmax(0, 1fr); }
			.bg-actions { grid-area: 1 / 2; align-self: end; margin-top: 0; }
		}
		/* Blur strength (label, slider, value): one control, in the hero on Album art and in the prompt bar on Backgrounds.
		   The label and the value are different sizes, so they share a baseline; the slider centres on their line. */
		.blur-field { display: flex; align-items: baseline; gap: 0.5rem; font-size: 0.875rem; line-height: 1.25rem; }
		.blur-field > .range { align-self: center; }
		.blur-value { min-width: 2ch; text-align: right; }
		.find-bar { background: var(--plate); box-shadow: 0 1px 0 var(--hairline); }
		.art-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(9.5rem, 1fr)); gap: 0.75rem; }
		.art-tile { position: relative; display: block; overflow: hidden; background: var(--well); border-radius: var(--radius-field); transition: transform 150ms ease-out; }
		.art-tile:hover { transform: translateY(-2px); }
		.art-tile:hover::after { box-shadow: inset 0 0 0 1px color-mix(in oklab, var(--color-base-content) 45%, transparent); }
		.art-tile.is-chosen::after { box-shadow: inset 0 0 0 3px var(--color-primary); }
		.art-cap {
			position: absolute; inset-inline: 0; bottom: 0; padding: 4px 8px; font-size: 12px; text-align: left;
			background: color-mix(in oklab, var(--color-base-100) 88%, transparent); opacity: 0; transition: opacity 150ms ease-out;
		}
		.art-tile:hover .art-cap, .art-tile:focus-visible .art-cap, .art-tile.is-chosen .art-cap { opacity: 1; }
		/* The chosen tile's mark: a larger hit gem that keeps its own rim, ringed off the picture. */
		.art-pick {
			--gem-size: 1rem; position: absolute; top: 0.5rem; right: 0.5rem;
			box-shadow: inset 0 0 0 1px color-mix(in oklab, black 30%, var(--color-success)), 0 0 0 2px var(--color-base-100);
		}

		/* Batch result line: starts on the prompt bar's text edge (its border plus its padding); label, counts and hints share a baseline. */
		.batch-result {
			display: flex; flex-wrap: wrap; align-items: baseline; gap: 0.25rem 1.25rem;
			padding-inline: calc(0.75rem + 1px); font-size: 0.875rem;
		}
		.batch-result .gem { margin-right: 0.375rem; }

		/* Prompt bar: the status sentence is the shared .prompt-status; this is the rule between the blur and the prompts. */
		.prompt-sep { width: 1px; height: 1.25rem; background: var(--hairline); }

		@media (prefers-reduced-motion: reduce) {
			.asset-tab, .asset-tab::after, .art-tile, .art-tile::after, .art-well::after, .art-cap { transition: none; }
			.art-tile:hover { transform: none; }
		}
	`,
})
export class ArtStudioComponent implements OnInit {
	private artStudioService = inject(ArtStudioService)
	catalogService = inject(CatalogService)

	// View state
	viewMode = signal<ViewMode>('albumArt')
	/** True once the first load finished, so counts and empty states don't claim "0 missing" before we know. */
	loadedOnce = signal(false)

	// Charts lists
	chartsMissingAlbumArt = signal<ChartArtMatch[]>([])
	chartsMissingBackground = signal<ChartArtMatch[]>([])
	filteredAlbumArtCharts = signal<ChartArtMatch[]>([])
	filteredBackgroundCharts = signal<ChartArtMatch[]>([])
	allChartsForBrowse = signal<ChartArtMatch[]>([])
	filteredBrowseCharts = signal<ChartArtMatch[]>([])
	allChartsForBrowseBackgrounds = signal<ChartArtMatch[]>([])
	filteredBrowseBackgroundCharts = signal<ChartArtMatch[]>([])
	loadingCharts = signal(false)
	browseShowMissingOnly = signal(false)
	browseBackgroundsShowMissingOnly = signal(false)

	// Album art cache for browse view (chartPath -> dataUrl)
	albumArtCache = signal<Map<string, string | null>>(new Map())
	loadingArtPaths = signal<Set<string>>(new Set())

	// Background cache for browse backgrounds view (chartPath -> dataUrl)
	backgroundCache = signal<Map<string, string | null>>(new Map())
	loadingBackgroundPaths = signal<Set<string>>(new Set())

	// Filter/sort state
	filterQuery = signal('')
	filterArtist = signal('')
	sortField = signal<'artist' | 'name'>('artist')
	sortDirection = signal<'asc' | 'desc'>('asc')
	albumArtArtistOptions = signal<string[]>([])
	backgroundArtistOptions = signal<string[]>([])
	browseArtistOptions = signal<string[]>([])
	browseBackgroundArtistOptions = signal<string[]>([])

	// Selected chart for single operations
	selectedChart = signal<ChartArtMatch | null>(null)

	// Multi-select for browse backgrounds
	selectedBrowseBackgroundIds = signal<Set<number>>(new Set())

	// Album art search
	albumArtResults = signal<AlbumArtResult[]>([])
	isSearchingArt = signal(false)
	searchError = signal<string | null>(null)

	// Progress
	downloadProgress = signal<ArtDownloadProgress | null>(null)
	isProcessing = signal(false)

	// Batch operations
	batchMode = signal(false)
	selectedChartIds = signal<Set<number>>(new Set())
	batchResults = signal<{ success: number; failed: number; skipped: number } | null>(null)

	// Blur setting for background generation
	blurAmount = signal(20)  // Default blur sigma (0-50, 0 = no blur, 50 = heavy blur)

	constructor() {
		// Effect to react to downloadProgress from service
		effect(() => {
			const progress = this.artStudioService.downloadProgress()
			this.downloadProgress.set(progress)

			if (progress?.phase === 'complete') {
				this.loadCharts()
				this.catalogService.refreshCharts()
				this.catalogService.refreshStats()
			}
		})

		// Effect to react to isProcessing from service
		effect(() => {
			this.isProcessing.set(this.artStudioService.isProcessing())
		})
	}

	ngOnInit(): void {
		this.loadCharts().then(() => {
			this.loadedOnce.set(true)
			// Check if we were navigated here with a pre-selected chart
			this.checkForPreselectedChart()
		})
	}

	private checkForPreselectedChart(): void {
		const stored = sessionStorage.getItem('selectedChartForArt')
		if (stored) {
			sessionStorage.removeItem('selectedChartForArt')
			try {
				const chartData = JSON.parse(stored)
				// Go to the appropriate view mode based on type
				if (chartData.type === 'album') {
					this.setViewMode('albumArt')
					// Create a ChartArtMatch and select it
					const chart: ChartArtMatch = {
						chartId: chartData.id,
						chartName: chartData.name,
						chartArtist: chartData.artist,
						chartAlbum: chartData.album || '',
						chartPath: chartData.path,
						hasBackground: false,
						hasAlbumArt: false,
						suggestedQuery: `${chartData.artist} ${chartData.album || chartData.name}`,
					}
					this.selectChart(chart)
				} else if (chartData.type === 'background') {
					this.setViewMode('backgrounds')
					// For backgrounds, just navigate to the view - can't pre-select single chart there
				}
			} catch (err) {
				console.error('Failed to parse pre-selected chart:', err)
			}
		}
	}

	async loadCharts(): Promise<void> {
		this.loadingCharts.set(true)

		try {
			// Always refresh the catalog first
			await this.catalogService.refreshCharts()

			const [albumArt, backgrounds] = await Promise.all([
				this.artStudioService.getChartsMissingAlbumArt(10000),
				this.artStudioService.getChartsMissingBackground(10000),
			])
			this.chartsMissingAlbumArt.set(albumArt)
			this.chartsMissingBackground.set(backgrounds)
			this.buildArtistOptions()
			this.applyAlbumArtFilter()
			this.applyBackgroundFilter()

			// If in browse mode, also refresh that data and clear cache
			if (this.viewMode() === 'browseAll') {
				this.albumArtCache.set(new Map())
				await this.loadAllChartsForBrowse()
			}
		} catch (err) {
			console.error('Failed to load charts:', err)
		} finally {
			this.loadingCharts.set(false)
		}
	}

	async loadAllChartsForBrowse(): Promise<void> {
		// Only set loading if not already loading (could be called from loadCharts)
		const wasLoading = this.loadingCharts()
		if (!wasLoading) {
			this.loadingCharts.set(true)
		}

		try {
			// Get all charts from the catalog service
			const allCharts = this.catalogService.charts()

			// Convert ChartRecord to ChartArtMatch format
			const chartsForBrowse = allCharts.map(chart => ({
				chartId: chart.id,
				chartName: chart.name,
				chartArtist: chart.artist,
				chartAlbum: chart.album || '',
				chartPath: chart.path,
				hasAlbumArt: chart.hasAlbumArt,
				hasBackground: chart.hasBackground,
				suggestedQuery: `${chart.artist} ${chart.album || chart.name}`,
			}))
			this.allChartsForBrowse.set(chartsForBrowse)

			// Build artist options for browse
			const artists = new Set<string>()
			chartsForBrowse.forEach(c => {
				if (c.chartArtist) artists.add(c.chartArtist)
			})
			this.browseArtistOptions.set(Array.from(artists).sort((a, b) =>
				a.toLowerCase().localeCompare(b.toLowerCase())
			))

			this.applyBrowseFilter()
		} catch (err) {
			console.error('Failed to load charts for browse:', err)
		} finally {
			// Only clear loading if we set it
			if (!wasLoading) {
				this.loadingCharts.set(false)
			}
		}
	}

	applyBrowseFilter(): void {
		let result = [...this.allChartsForBrowse()]

		// Filter by missing art only
		if (this.browseShowMissingOnly()) {
			result = result.filter(c => !c.hasAlbumArt)
		}

		// Filter by search query
		const query = this.filterQuery()
		if (query) {
			const queryLower = query.toLowerCase()
			result = result.filter(c =>
				c.chartName.toLowerCase().includes(queryLower) ||
				c.chartArtist.toLowerCase().includes(queryLower)
			)
		}

		// Filter by artist
		const artist = this.filterArtist()
		if (artist) {
			result = result.filter(c => c.chartArtist === artist)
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

		this.filteredBrowseCharts.set(result)

		// Pre-load visible album art (first 50)
		this.preloadAlbumArt(result.slice(0, 50))
	}

	/**
	 * Get album art URL for a chart - returns cached data URL or triggers load
	 */
	getAlbumArtUrl(chart: ChartArtMatch): string | null {
		if (!chart.hasAlbumArt) return null

		const cache = this.albumArtCache()
		// Return cached if available
		if (cache.has(chart.chartPath)) {
			return cache.get(chart.chartPath) || null
		}

		// Trigger async load if not already loading
		const loading = this.loadingArtPaths()
		if (!loading.has(chart.chartPath)) {
			this.loadAlbumArt(chart.chartPath)
		}

		return null // Will show placeholder until loaded
	}

	/**
	 * Load album art asynchronously and cache it
	 */
	private async loadAlbumArt(chartPath: string): Promise<void> {
		if (this.loadingArtPaths().has(chartPath)) return

		this.loadingArtPaths.update(paths => {
			const newPaths = new Set(paths)
			newPaths.add(chartPath)
			return newPaths
		})

		try {
			const dataUrl = await this.artStudioService.getAlbumArtDataUrl(chartPath)
			this.albumArtCache.update(cache => {
				const newCache = new Map(cache)
				newCache.set(chartPath, dataUrl)
				return newCache
			})
		} catch (err) {
			console.error('Failed to load album art:', err)
			this.albumArtCache.update(cache => {
				const newCache = new Map(cache)
				newCache.set(chartPath, null)
				return newCache
			})
		} finally {
			this.loadingArtPaths.update(paths => {
				const newPaths = new Set(paths)
				newPaths.delete(chartPath)
				return newPaths
			})
		}
	}

	/**
	 * Pre-load album art for a batch of charts
	 */
	private async preloadAlbumArt(charts: ChartArtMatch[]): Promise<void> {
		const cache = this.albumArtCache()
		const loading = this.loadingArtPaths()
		const toLoad = charts.filter(c =>
			c.hasAlbumArt &&
			!cache.has(c.chartPath) &&
			!loading.has(c.chartPath)
		)

		// Load in batches of 10 to avoid overwhelming
		for (let i = 0; i < toLoad.length; i += 10) {
			const batch = toLoad.slice(i, i + 10)
			await Promise.all(batch.map(c => this.loadAlbumArt(c.chartPath)))
		}
	}

	// ==================== Browse Backgrounds Methods ====================

	async loadAllChartsForBrowseBackgrounds(): Promise<void> {
		this.loadingCharts.set(true)

		try {
			const allCharts = this.catalogService.charts()

			// Convert ChartRecord to ChartArtMatch format
			const chartsForBrowse = allCharts.map(chart => ({
				chartId: chart.id,
				chartName: chart.name,
				chartArtist: chart.artist,
				chartAlbum: chart.album || '',
				chartPath: chart.path,
				hasAlbumArt: chart.hasAlbumArt,
				hasBackground: chart.hasBackground,
				suggestedQuery: `${chart.artist} ${chart.album || chart.name}`,
			}))
			this.allChartsForBrowseBackgrounds.set(chartsForBrowse)

			// Build artist options
			const artists = new Set<string>()
			chartsForBrowse.forEach(c => {
				if (c.chartArtist) artists.add(c.chartArtist)
			})
			this.browseBackgroundArtistOptions.set(Array.from(artists).sort((a, b) =>
				a.toLowerCase().localeCompare(b.toLowerCase())
			))

			this.applyBrowseBackgroundsFilter()
		} catch (err) {
			console.error('Failed to load charts for browse backgrounds:', err)
		} finally {
			this.loadingCharts.set(false)
		}
	}

	applyBrowseBackgroundsFilter(): void {
		let result = [...this.allChartsForBrowseBackgrounds()]

		// Filter by missing only
		if (this.browseBackgroundsShowMissingOnly()) {
			result = result.filter(c => !c.hasBackground)
		}

		// Filter by search query
		const query = this.filterQuery()
		if (query) {
			const queryLower = query.toLowerCase()
			result = result.filter(c =>
				c.chartName.toLowerCase().includes(queryLower) ||
				c.chartArtist.toLowerCase().includes(queryLower)
			)
		}

		// Filter by artist
		const artist = this.filterArtist()
		if (artist) {
			result = result.filter(c => c.chartArtist === artist)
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

		this.filteredBrowseBackgroundCharts.set(result)

		// Pre-load visible backgrounds (first 50)
		this.preloadBackgrounds(result.slice(0, 50))
	}

	/**
	 * Get background URL for a chart - returns cached data URL or triggers load
	 */
	getBackgroundUrl(chart: ChartArtMatch): string | null {
		if (!chart.hasBackground) return null

		const cache = this.backgroundCache()
		// Return cached if available
		if (cache.has(chart.chartPath)) {
			return cache.get(chart.chartPath) || null
		}

		// Trigger async load if not already loading
		const loading = this.loadingBackgroundPaths()
		if (!loading.has(chart.chartPath)) {
			this.loadBackground(chart.chartPath)
		}

		return null
	}

	/**
	 * Load background asynchronously and cache it
	 */
	private async loadBackground(chartPath: string): Promise<void> {
		if (this.loadingBackgroundPaths().has(chartPath)) return

		this.loadingBackgroundPaths.update(paths => {
			const newPaths = new Set(paths)
			newPaths.add(chartPath)
			return newPaths
		})

		try {
			const dataUrl = await this.artStudioService.getBackgroundDataUrl(chartPath)
			this.backgroundCache.update(cache => {
				const newCache = new Map(cache)
				newCache.set(chartPath, dataUrl)
				return newCache
			})
		} catch (err) {
			console.error('Failed to load background:', err)
			this.backgroundCache.update(cache => {
				const newCache = new Map(cache)
				newCache.set(chartPath, null)
				return newCache
			})
		} finally {
			this.loadingBackgroundPaths.update(paths => {
				const newPaths = new Set(paths)
				newPaths.delete(chartPath)
				return newPaths
			})
		}
	}

	/**
	 * Pre-load backgrounds for a batch of charts
	 */
	private async preloadBackgrounds(charts: ChartArtMatch[]): Promise<void> {
		const cache = this.backgroundCache()
		const loading = this.loadingBackgroundPaths()
		const toLoad = charts.filter(c =>
			c.hasBackground &&
			!cache.has(c.chartPath) &&
			!loading.has(c.chartPath)
		)

		// Load in batches of 10
		for (let i = 0; i < toLoad.length; i += 10) {
			const batch = toLoad.slice(i, i + 10)
			await Promise.all(batch.map(c => this.loadBackground(c.chartPath)))
		}
	}

	/**
	 * Toggle selection for browse backgrounds multi-select
	 */
	toggleBrowseBackgroundSelection(chartId: number): void {
		this.selectedBrowseBackgroundIds.update(ids => {
			const newIds = new Set(ids)
			if (newIds.has(chartId)) {
				newIds.delete(chartId)
			} else {
				newIds.add(chartId)
			}
			return newIds
		})
	}

	/**
	 * Select all visible charts in browse backgrounds
	 */
	selectAllBrowseBackgrounds(): void {
		const filtered = this.filteredBrowseBackgroundCharts()
		const selected = this.selectedBrowseBackgroundIds()
		if (selected.size === filtered.length) {
			this.selectedBrowseBackgroundIds.set(new Set())
		} else {
			this.selectedBrowseBackgroundIds.set(new Set(filtered.map(c => c.chartId)))
		}
	}

	/**
	 * Regenerate backgrounds for selected charts in browse mode
	 */
	async regenerateSelectedBackgrounds(): Promise<void> {
		const selectedIds = this.selectedBrowseBackgroundIds()
		if (selectedIds.size === 0) return

		const confirmed = confirm(
			`Regenerate backgrounds for ${selectedIds.size} charts with blur amount ${this.blurAmount()}?\n\n` +
			`This will delete and recreate the backgrounds.`
		)
		if (!confirmed) return

		this.isProcessing.set(true)
		this.batchResults.set(null)

		try {
			const result = await window.electron.invoke.artBatchRegenerateBackgrounds({
				chartIds: Array.from(selectedIds),
				blurAmount: this.blurAmount(),
			})
			this.batchResults.set(result)

			// Clear cache for regenerated backgrounds
			selectedIds.forEach(id => {
				const chart = this.allChartsForBrowseBackgrounds().find(c => c.chartId === id)
				if (chart) {
					this.backgroundCache.update(cache => {
						const newCache = new Map(cache)
						newCache.delete(chart.chartPath)
						return newCache
					})
					chart.hasBackground = true
				}
			})

			// Reload backgrounds
			const chartsToReload = this.filteredBrowseBackgroundCharts().filter(
				c => selectedIds.has(c.chartId)
			)
			this.preloadBackgrounds(chartsToReload)

			this.selectedBrowseBackgroundIds.set(new Set())
			this.catalogService.refreshCharts()
			this.catalogService.refreshStats()
		} catch (err) {
			console.error('Batch regenerate failed:', err)
		} finally {
			this.isProcessing.set(false)
		}
	}

	/**
	 * Regenerate background for single selected chart
	 */
	async regenerateSingleBackground(): Promise<void> {
		const chart = this.selectedChart()
		if (!chart) return

		const chartPath = chart.chartPath

		try {
			this.isProcessing.set(true)

			await this.artStudioService.generateBackground({
				chartId: chart.chartId,
				outputPath: chartPath,
				style: chart.hasAlbumArt ? 'blur' : 'gradient',
				blurAmount: this.blurAmount(),
			})

			// Clear cache and reload
			this.backgroundCache.update(cache => {
				const newCache = new Map(cache)
				newCache.delete(chartPath)
				return newCache
			})
			chart.hasBackground = true

			const chartInList = this.allChartsForBrowseBackgrounds().find(c => c.chartId === chart?.chartId)
			if (chartInList) {
				chartInList.hasBackground = true
			}

			// Reload the background
			this.loadBackground(chartPath)

			this.catalogService.refreshCharts()
			this.catalogService.refreshStats()
		} catch (err) {
			console.error('Failed to regenerate background:', err)
		} finally {
			this.isProcessing.set(false)
		}
	}

	buildArtistOptions(): void {
		const albumArtArtists = new Set<string>()
		this.chartsMissingAlbumArt().forEach(c => {
			if (c.chartArtist) albumArtArtists.add(c.chartArtist)
		})
		this.albumArtArtistOptions.set(Array.from(albumArtArtists).sort((a, b) =>
			a.toLowerCase().localeCompare(b.toLowerCase())
		))

		const bgArtists = new Set<string>()
		this.chartsMissingBackground().forEach(c => {
			if (c.chartArtist) bgArtists.add(c.chartArtist)
		})
		this.backgroundArtistOptions.set(Array.from(bgArtists).sort((a, b) =>
			a.toLowerCase().localeCompare(b.toLowerCase())
		))
	}

	applyAlbumArtFilter(): void {
		let result = [...this.chartsMissingAlbumArt()]

		const query = this.filterQuery()
		if (query) {
			const queryLower = query.toLowerCase()
			result = result.filter(c =>
				c.chartName.toLowerCase().includes(queryLower) ||
				c.chartArtist.toLowerCase().includes(queryLower)
			)
		}

		const artist = this.filterArtist()
		if (artist) {
			result = result.filter(c => c.chartArtist === artist)
		}

		const field = this.sortField()
		const direction = this.sortDirection()
		result.sort((a, b) => {
			const aVal = field === 'artist' ? a.chartArtist : a.chartName
			const bVal = field === 'artist' ? b.chartArtist : b.chartName
			const cmp = aVal.toLowerCase().localeCompare(bVal.toLowerCase())
			return direction === 'asc' ? cmp : -cmp
		})

		this.filteredAlbumArtCharts.set(result)
	}

	applyBackgroundFilter(): void {
		let result = [...this.chartsMissingBackground()]

		const query = this.filterQuery()
		if (query) {
			const queryLower = query.toLowerCase()
			result = result.filter(c =>
				c.chartName.toLowerCase().includes(queryLower) ||
				c.chartArtist.toLowerCase().includes(queryLower)
			)
		}

		const artist = this.filterArtist()
		if (artist) {
			result = result.filter(c => c.chartArtist === artist)
		}

		const field = this.sortField()
		const direction = this.sortDirection()
		result.sort((a, b) => {
			const aVal = field === 'artist' ? a.chartArtist : a.chartName
			const bVal = field === 'artist' ? b.chartArtist : b.chartName
			const cmp = aVal.toLowerCase().localeCompare(bVal.toLowerCase())
			return direction === 'asc' ? cmp : -cmp
		})

		this.filteredBackgroundCharts.set(result)
	}

	toggleSortDirection(): void {
		this.sortDirection.update(d => d === 'asc' ? 'desc' : 'asc')
		this.applyAlbumArtFilter()
		this.applyBackgroundFilter()
	}

	clearFilters(): void {
		this.filterQuery.set('')
		this.filterArtist.set('')
		this.applyAlbumArtFilter()
		this.applyBackgroundFilter()
	}

	setViewMode(mode: ViewMode): void {
		this.viewMode.set(mode)
		this.selectedChart.set(null)
		this.albumArtResults.set([])
		this.searchError.set(null)
		this.batchMode.set(false)
		this.selectedChartIds.set(new Set())
		this.selectedBrowseBackgroundIds.set(new Set())
		this.batchResults.set(null)
		this.filterQuery.set('')
		this.filterArtist.set('')
		this.applyAlbumArtFilter()
		this.applyBackgroundFilter()

		// Load all charts when entering browse modes
		if (mode === 'browseAll') {
			this.loadAllChartsForBrowse()
		} else if (mode === 'browseBackgrounds') {
			this.loadAllChartsForBrowseBackgrounds()
		}
	}

	selectChart(chart: ChartArtMatch): void {
		this.selectedChart.set(chart)
		this.albumArtResults.set([])
		this.searchError.set(null)

		// Auto-search for album art
		if (this.viewMode() === 'albumArt') {
			this.searchAlbumArt()
		}
	}

	async searchAlbumArt(): Promise<void> {
		const chart = this.selectedChart()
		if (!chart) return

		this.isSearchingArt.set(true)
		this.searchError.set(null)
		this.albumArtResults.set([])

		// An edited query is searched as typed; the untouched default keeps the artist + album search with its
		// artist-only fallback.
		const query = this.artQuery().trim()
		const custom = query !== '' && query !== this.defaultArtQuery()

		try {
			const results = custom
				? await this.artStudioService.searchAlbumArt(query, '')
				: await this.artStudioService.searchAlbumArt(chart.chartArtist, chart.chartAlbum || chart.chartName)
			this.albumArtResults.set(results)

			if (results.length === 0) {
				this.searchError.set('No album art found on iTunes. Edit the search (try just the album or the artist) and search again.')
			}
		} catch (err) {
			this.searchError.set(`Search failed: ${err}`)
		} finally {
			this.isSearchingArt.set(false)
		}
	}

	async downloadAlbumArt(result: AlbumArtResult): Promise<void> {
		const chart = this.selectedChart()
		if (!chart) return

		const chartPath = chart.chartPath
		const chartId = chart.chartId

		try {
			await this.artStudioService.downloadImage({
				chartId: chart.chartId,
				imageUrl: result.url,
				outputPath: chart.chartPath,
				type: 'album',
			})

			// Invalidate the cache for this chart so it reloads
			this.albumArtCache.update(cache => {
				const newCache = new Map(cache)
				newCache.delete(chartPath)
				return newCache
			})

			// Update the chart's hasAlbumArt flag in browse list
			const chartInBrowse = this.allChartsForBrowse().find(c => c.chartId === chartId)
			if (chartInBrowse) {
				chartInBrowse.hasAlbumArt = true
			}

			// Update selected chart
			chart.hasAlbumArt = true

			// Remove from missing list
			this.chartsMissingAlbumArt.update(charts =>
				charts.filter(c => c.chartId !== chartId)
			)
			this.applyAlbumArtFilter()

			// Clear search results but keep chart selected to show updated art
			this.albumArtResults.set([])

			// Refresh catalog
			this.catalogService.refreshCharts()
			this.catalogService.refreshStats()

			// Force reload of this chart's album art
			this.loadAlbumArt(chartPath)
		} catch (err) {
			console.error('Download failed:', err)
		}
	}

	async generateBackground(): Promise<void> {
		const chart = this.selectedChart()
		if (!chart) return

		try {
			await this.artStudioService.generateBackground({
				chartId: chart.chartId,
				outputPath: chart.chartPath,
				style: chart.hasAlbumArt ? 'blur' : 'gradient',
				blurAmount: this.blurAmount(),
			})

			// Remove from list and clear selection
			this.chartsMissingBackground.update(charts =>
				charts.filter(c => c.chartId !== chart?.chartId)
			)
			this.applyBackgroundFilter()
			this.selectedChart.set(null)
		} catch (err) {
			console.error('Generate failed:', err)
		}
	}

	// Batch operations
	toggleBatchMode(): void {
		this.batchMode.update(v => !v)
		this.selectedChartIds.set(new Set())
		this.batchResults.set(null)
	}

	toggleChartSelection(chartId: number): void {
		this.selectedChartIds.update(ids => {
			const newIds = new Set(ids)
			if (newIds.has(chartId)) {
				newIds.delete(chartId)
			} else {
				newIds.add(chartId)
			}
			return newIds
		})
	}

	selectAll(charts: ChartArtMatch[]): void {
		const ids = this.selectedChartIds()
		if (ids.size === charts.length) {
			this.selectedChartIds.set(new Set())
		} else {
			this.selectedChartIds.set(new Set(charts.map(c => c.chartId)))
		}
	}

	async batchFetchAlbumArt(): Promise<void> {
		const ids = this.selectedChartIds()
		if (ids.size === 0) return

		this.batchResults.set(null)

		try {
			const results = await this.artStudioService.batchFetchAlbumArt(Array.from(ids))
			this.batchResults.set(results)
			await this.loadCharts()
			this.selectedChartIds.set(new Set())
		} catch (err) {
			console.error('Batch fetch failed:', err)
		}
	}

	async batchGenerateBackgrounds(): Promise<void> {
		const ids = this.selectedChartIds()
		if (ids.size === 0) return

		this.batchResults.set(null)

		try {
			const results = await this.artStudioService.batchGenerateBackgrounds(Array.from(ids))
			this.batchResults.set(results)
			await this.loadCharts()
			this.selectedChartIds.set(new Set())
		} catch (err) {
			console.error('Batch generate failed:', err)
		}
	}

	async batchDeleteBackgrounds(): Promise<void> {
		const ids = this.selectedChartIds()
		if (ids.size === 0) return

		const confirmed = confirm(`Delete backgrounds from ${ids.size} charts?`)
		if (!confirmed) return

		this.batchResults.set(null)
		this.isProcessing.set(true)

		try {
			const result = await window.electron.invoke.artBatchDeleteBackgrounds(Array.from(ids))
			this.batchResults.set({ success: result.success, failed: result.failed, skipped: 0 })
			await this.loadCharts()
			this.selectedChartIds.set(new Set())
		} catch (err) {
			console.error('Batch delete failed:', err)
		} finally {
			this.isProcessing.set(false)
		}
	}

	async batchRegenerateBackgrounds(): Promise<void> {
		const ids = this.selectedChartIds()
		if (ids.size === 0) return

		const confirmed = confirm(
			`Regenerate backgrounds for ${ids.size} charts with blur amount ${this.blurAmount()}?\n\n` +
			`This will delete existing backgrounds and create new ones.`
		)
		if (!confirmed) return

		this.batchResults.set(null)
		this.isProcessing.set(true)

		try {
			const result = await window.electron.invoke.artBatchRegenerateBackgrounds({
				chartIds: Array.from(ids),
				blurAmount: this.blurAmount(),
			})
			this.batchResults.set(result)
			await this.loadCharts()
			this.selectedChartIds.set(new Set())
		} catch (err) {
			console.error('Batch regenerate failed:', err)
		} finally {
			this.isProcessing.set(false)
		}
	}

	goBack(): void {
		this.selectedChart.set(null)
		this.albumArtResults.set([])
		this.searchError.set(null)
	}

	async deleteSelectedAlbumArt(): Promise<void> {
		const chart = this.selectedChart()
		if (!chart) return

		const confirmed = confirm(`Delete album art for "${chart.chartName}"?`)
		if (!confirmed) return

		const chartPath = chart.chartPath

		try {
			await this.artStudioService.deleteAlbumArt(chart.chartId)

			// Clear the cache for this chart
			this.albumArtCache.update(cache => {
				const newCache = new Map(cache)
				newCache.delete(chartPath)
				return newCache
			})

			// Update the local data
			chart.hasAlbumArt = false
			const chartInList = this.allChartsForBrowse().find(c => c.chartId === chart?.chartId)
			if (chartInList) {
				chartInList.hasAlbumArt = false
			}

			// Refresh catalog
			this.catalogService.refreshCharts()
			this.catalogService.refreshStats()
		} catch (err) {
			console.error('Failed to delete album art:', err)
		}
	}

	async regenerateSelectedBackground(): Promise<void> {
		const chart = this.selectedChart()
		if (!chart || !chart.hasAlbumArt) return

		try {
			this.isProcessing.set(true)

			await this.artStudioService.generateBackground({
				chartId: chart.chartId,
				outputPath: chart.chartPath,
				style: 'blur',
				blurAmount: this.blurAmount(),
			})

			// Update the local data
			chart.hasBackground = true
			const chartInList = this.allChartsForBrowse().find(c => c.chartId === chart?.chartId)
			if (chartInList) {
				chartInList.hasBackground = true
			}

			// Refresh catalog
			this.catalogService.refreshCharts()
			this.catalogService.refreshStats()

		} catch (err) {
			console.error('Failed to regenerate background:', err)
		} finally {
			this.isProcessing.set(false)
		}
	}

	// Event handlers for template two-way binding
	onFilterQueryChange(value: string): void {
		this.filterQuery.set(value)
	}

	onFilterArtistChange(value: string): void {
		this.filterArtist.set(value)
	}

	onSortFieldChange(value: 'artist' | 'name'): void {
		this.sortField.set(value)
	}

	onBrowseShowMissingOnlyChange(value: boolean): void {
		this.browseShowMissingOnly.set(value)
		this.applyBrowseFilter()
	}

	onBrowseBackgroundsShowMissingOnlyChange(value: boolean): void {
		this.browseBackgroundsShowMissingOnly.set(value)
		this.applyBrowseBackgroundsFilter()
	}

	onBlurAmountChange(value: number): void {
		this.blurAmount.set(value)
	}

	clearBatchResults(): void {
		this.batchResults.set(null)
	}

	// ==================== Layout helpers (list | detail, stage header, prompt bar) ====================

	/** Album art modes vs background modes, and "missing" vs "all charts" scope. */
	isArtMode = computed(() => this.viewMode() === 'albumArt' || this.viewMode() === 'browseAll')
	showAll = computed(() => this.viewMode() === 'browseAll' || this.viewMode() === 'browseBackgrounds')

	/** The filtered list the left panel shows in the current mode. */
	currentCharts = computed(() => {
		switch (this.viewMode()) {
			case 'albumArt': return this.filteredAlbumArtCharts()
			case 'backgrounds': return this.filteredBackgroundCharts()
			case 'browseAll': return this.filteredBrowseCharts()
			case 'browseBackgrounds': return this.filteredBrowseBackgroundCharts()
		}
	})

	/** Unfiltered size of the current list. */
	scopeTotal = computed(() => {
		switch (this.viewMode()) {
			case 'albumArt': return this.chartsMissingAlbumArt().length
			case 'backgrounds': return this.chartsMissingBackground().length
			case 'browseAll': return this.allChartsForBrowse().length
			case 'browseBackgrounds': return this.allChartsForBrowseBackgrounds().length
		}
	})

	artistOptions = computed(() => {
		switch (this.viewMode()) {
			case 'albumArt': return this.albumArtArtistOptions()
			case 'backgrounds': return this.backgroundArtistOptions()
			case 'browseAll': return this.browseArtistOptions()
			case 'browseBackgrounds': return this.browseBackgroundArtistOptions()
		}
	})

	/** How many rows are rendered; resets to one page when the list's mode or filters change. */
	listLimit = linkedSignal({
		source: () => [this.viewMode(), this.filterQuery(), this.filterArtist()],
		computation: () => LIST_PAGE,
	})
	visibleCharts = computed(() => this.currentCharts().slice(0, this.listLimit()))

	showMoreCharts(): void {
		this.listLimit.update(n => n + LIST_PAGE)
	}

	readonly skeletonRows = Array.from({ length: 12 }, (_, i) => i)
	readonly skeletonTiles = Array.from({ length: 8 }, (_, i) => i)

	/** With no library at all, "every chart has art" would be a false claim. */
	libraryEmpty = computed(() => (this.catalogService.stats()?.totalCharts ?? 0) === 0)

	/** Ticked charts for batch work: browse-backgrounds keeps its own set, the other modes share one. */
	batchSelection = computed(() =>
		this.viewMode() === 'browseBackgrounds' ? this.selectedBrowseBackgroundIds() : this.selectedChartIds()
	)
	allTicked = computed(() => {
		const count = this.currentCharts().length
		return count > 0 && this.batchSelection().size === count
	})
	someTicked = computed(() => this.batchSelection().size > 0 && !this.allTicked())

	toggleTicked(chartId: number): void {
		if (this.viewMode() === 'browseBackgrounds') {
			this.toggleBrowseBackgroundSelection(chartId)
		} else {
			this.toggleChartSelection(chartId)
		}
	}

	/** The last row ticked or unticked: one end of a Shift-click range. */
	private tickAnchor: number | null = null

	/** A tick box click. With Shift held, every row from the last one clicked to this one takes this row's new state. */
	onTickClick(chartId: number, event: MouseEvent): void {
		const on = (event.target as HTMLInputElement).checked
		const ids = event.shiftKey ? rangeKeys(this.visibleCharts().map(c => c.chartId), this.tickAnchor, chartId) : [chartId]
		const selection = this.viewMode() === 'browseBackgrounds' ? this.selectedBrowseBackgroundIds : this.selectedChartIds
		selection.update(set => withKeys(set, ids, on))
		this.tickAnchor = chartId
		// Shift-click also selects the page text between the clicks: drop it.
		if (event.shiftKey) window.getSelection()?.removeAllRanges()
	}

	toggleTickAll(): void {
		if (this.viewMode() === 'browseBackgrounds') {
			this.selectAllBrowseBackgrounds()
		} else {
			this.selectAll(this.currentCharts())
		}
	}

	setAsset(asset: 'art' | 'background'): void {
		const all = this.showAll()
		const mode: ViewMode = asset === 'art' ? (all ? 'browseAll' : 'albumArt') : (all ? 'browseBackgrounds' : 'backgrounds')
		if (mode !== this.viewMode()) this.setViewMode(mode)
	}

	setScope(all: boolean): void {
		const art = this.isArtMode()
		const mode: ViewMode = art ? (all ? 'browseAll' : 'albumArt') : (all ? 'browseBackgrounds' : 'backgrounds')
		if (mode !== this.viewMode()) this.setViewMode(mode)
	}

	applyCurrentFilter(): void {
		switch (this.viewMode()) {
			case 'albumArt': this.applyAlbumArtFilter(); break
			case 'backgrounds': this.applyBackgroundFilter(); break
			case 'browseAll': this.applyBrowseFilter(); break
			case 'browseBackgrounds': this.applyBrowseBackgroundsFilter(); break
		}
	}

	resetFilters(): void {
		this.clearFilters()
		this.applyCurrentFilter()
	}

	/** Sort strip: choosing a field keeps the direction and re-sorts the current list. */
	setSortField(field: 'artist' | 'name'): void {
		if (this.sortField() === field) return
		this.onSortFieldChange(field)
		this.applyCurrentFilter()
	}

	/** Sort strip direction button: A to Z / Z to A for the current list (any mode, browse lists included). */
	flipSortDirection(): void {
		this.sortDirection.update(d => d === 'asc' ? 'desc' : 'asc')
		this.applyCurrentFilter()
	}

	ariaSort(field: 'artist' | 'name'): string | null {
		if (this.sortField() !== field) return null
		return this.sortDirection() === 'asc' ? 'ascending' : 'descending'
	}

	/** Enter opens a row, Space ticks it, arrow keys move between rows. */
	onRowKey(event: KeyboardEvent, chart: ChartArtMatch): void {
		if (event.target !== event.currentTarget) return
		switch (event.key) {
			case 'Enter':
				this.selectChart(chart)
				break
			case ' ':
				this.toggleTicked(chart.chartId)
				break
			case 'ArrowDown':
			case 'ArrowUp': {
				const row = event.currentTarget as HTMLElement
				const next = (event.key === 'ArrowDown' ? row.nextElementSibling : row.previousElementSibling) as HTMLElement | null
				next?.focus()
				break
			}
			default:
				return
		}
		event.preventDefault()
	}

	async reload(): Promise<void> {
		await this.loadCharts()
		if (this.viewMode() === 'browseBackgrounds') {
			await this.loadAllChartsForBrowseBackgrounds()
		}
	}

	/** "All charts" lists the library catalog's loaded page; this pulls in the next one. */
	async loadMoreLibrary(): Promise<void> {
		await this.catalogService.loadMoreCharts()
		if (this.viewMode() === 'browseAll') {
			await this.loadAllChartsForBrowse()
		} else if (this.viewMode() === 'browseBackgrounds') {
			await this.loadAllChartsForBrowseBackgrounds()
		}
	}

	// ----- Stage header and prompt bar -----

	/**
	 * The starburst: the current list's size once it is known ("12 missing", or "4,816 charts" under All charts).
	 * None with an empty library, where "0 missing" would be a false all-clear.
	 */
	headerBadge = computed(() => {
		if (!this.loadedOnce() || (this.loadingCharts() && this.scopeTotal() === 0) || this.libraryEmpty()) return undefined
		return this.scopeTotal()
	})
	headerBadgeLabel = computed(() => this.showAll() ? 'charts' : 'missing')

	tickedCount = computed(() => this.batchSelection().size)

	/**
	 * One lit (primary) button per screen state: the batch action in the prompt bar, unless a chart is open and nothing
	 * is ticked, when the open chart's next step lights instead.
	 */
	batchLit = computed(() => !this.selectedChart() || this.tickedCount() > 0)
	detailLit = computed(() => !this.batchLit())

	missingArtFigure = computed(() => this.loadedOnce() ? this.chartsMissingAlbumArt().length.toLocaleString() : '-')
	missingBackgroundFigure = computed(() => this.loadedOnce() ? this.chartsMissingBackground().length.toLocaleString() : '-')

	// ----- Batch jobs: progress comes from artDownloadProgress events, which carry the chart being worked on -----

	batchRunning = signal(false)
	private batchIds = signal<number[]>([])
	private batchStartEvent: ArtDownloadProgress | null = null

	private batchStep = computed(() => {
		if (!this.batchRunning()) return null
		const progress = this.downloadProgress()
		if (!progress || progress === this.batchStartEvent || progress.chartId == null) return null
		const index = this.batchIds().indexOf(progress.chartId)
		if (index < 0) return null
		const share = progress.phase === 'complete' ? 1 : Math.min(1, Math.max(0, progress.percent / 100))
		return { index, share }
	})

	/** Header tube: undefined (no tube) unless a batch runs; null (sweeping) until the first chart reports. */
	batchProgress = computed<number | null | undefined>(() => {
		if (!this.batchRunning()) return undefined
		const step = this.batchStep()
		const total = this.batchIds().length
		return step && total ? (step.index + step.share) / total : null
	})

	batchStatus = computed(() => {
		if (!this.batchRunning()) return ''
		const step = this.batchStep()
		const total = this.batchIds().length
		return step ? `Working on ${step.index + 1} of ${total}` : `Working on ${total} chart${total === 1 ? '' : 's'}`
	})

	/** Batch buttons are off with nothing ticked or while any art job runs. */
	batchBlocked = computed(() => this.batchSelection().size === 0 || this.isProcessing() || this.batchRunning())

	/** Prompt-bar status while a batch runs: the chart being worked on (null until one reports) and the batch size. */
	batchPosition = computed(() => {
		const step = this.batchStep()
		return step ? step.index + 1 : null
	})
	batchTotal = computed(() => this.batchIds().length)

	/** Runs one of the existing batch methods and tracks it for the header tube. */
	async runBatch(job: BatchJob): Promise<void> {
		if (this.batchRunning()) return
		const ids = Array.from(this.batchSelection())
		if (ids.length === 0) return

		this.batchIds.set(ids)
		this.batchStartEvent = this.downloadProgress()
		this.batchRunning.set(true)
		try {
			switch (job) {
				case 'fetchArt':
					await this.batchFetchAlbumArt()
					break
				case 'generate':
					await this.batchGenerateBackgrounds()
					break
				case 'regenerate':
					await (this.viewMode() === 'browseBackgrounds' ? this.regenerateSelectedBackgrounds() : this.batchRegenerateBackgrounds())
					break
				case 'delete':
					await this.batchDeleteBackgrounds()
					break
			}
		} finally {
			this.batchRunning.set(false)
		}
	}

	skippedHint = computed(() => {
		switch (this.viewMode()) {
			case 'albumArt':
			case 'browseAll': return 'already had album art'
			case 'backgrounds': return 'already had a background'
			case 'browseBackgrounds': return 'no album art to blur, background kept'
		}
	})

	failedHint = computed(() => this.isArtMode() ? 'no iTunes match, or the download failed' : 'the chart could not be read or written')

	// ----- Selected chart: single-chart work -----

	/**
	 * Starts loading the open chart's album art and background previews (and reloads them when their cache entry is
	 * cleared). The template only reads the caches: writing signals while a template renders is an error (NG0600).
	 */
	private loadSelectedPreviews = effect(() => {
		const chart = this.selectedChart()
		const artCache = this.albumArtCache()
		const backgroundCache = this.backgroundCache()
		if (!chart) return
		untracked(() => {
			if (chart.hasAlbumArt && !artCache.has(chart.chartPath)) this.getAlbumArtUrl(chart)
			if (chart.hasBackground && !backgroundCache.has(chart.chartPath)) this.getBackgroundUrl(chart)
		})
	})

	/** Single (non-batch) work in progress for the open chart. */
	singleJob = computed<'art' | 'background' | null>(() => {
		if (!this.isProcessing() || this.batchRunning()) return null
		const progress = this.downloadProgress()
		if (progress?.phase === 'downloading') return 'art'
		if (progress?.phase === 'processing') return 'background'
		return null
	})

	/** The service reports download / generate failures as an error event for the chart. */
	selectedError = computed(() => {
		const progress = this.downloadProgress()
		const chart = this.selectedChart()
		if (progress?.phase !== 'error' || !chart || progress.chartId !== chart.chartId) return null
		return progress.message.replace(/^Error:\s*/, '').replace(/\.\s*$/, '')
	})

	/** Generates or regenerates the open chart's background (blurred art, or a gradient without art) and keeps it open. */
	async generateSelectedBackground(): Promise<void> {
		await this.regenerateSingleBackground()
	}

	async deleteArt(): Promise<void> {
		const chart = this.selectedChart()
		if (!chart?.hasAlbumArt) return
		await this.deleteSelectedAlbumArt()
		if (!chart.hasAlbumArt) {
			// Put it back on the missing list and keep the header counts honest.
			await this.loadCharts()
		}
	}

	// ----- Album art search -----

	defaultArtQuery = computed(() => {
		const chart = this.selectedChart()
		return chart ? `${chart.chartArtist} ${chart.chartAlbum || chart.chartName}`.trim() : ''
	})
	/** Editable search text; resets to the chart's artist + album whenever another chart opens. */
	artQuery = linkedSignal(() => this.defaultArtQuery())

	/** The result picked in the grid; cleared whenever the results change. */
	chosenArt = linkedSignal<AlbumArtResult[], AlbumArtResult | null>({
		source: this.albumArtResults,
		computation: () => null,
	})

	async useChosenArt(): Promise<void> {
		const result = this.chosenArt()
		if (!result || this.isProcessing()) return
		await this.downloadAlbumArt(result)
	}

	/** Pixel sizes of loaded images (search results by URL, previews by `art:` / `bg:` + chart path). */
	imageSizes = signal<Record<string, string>>({})

	noteImageSize(key: string, event: Event): void {
		const img = event.target as HTMLImageElement
		if (!img.naturalWidth) return
		const size = `${img.naturalWidth} × ${img.naturalHeight}`
		if (this.imageSizes()[key] !== size) {
			this.imageSizes.update(sizes => ({ ...sizes, [key]: size }))
		}
	}

	sourceLabel(source: AlbumArtResult['source']): string {
		return SOURCE_LABELS[source] ?? source
	}

	resultLabel(result: AlbumArtResult): string {
		return `${this.sourceLabel(result.source)} · ${this.imageSizes()[result.url] ?? result.size}`
	}
}
