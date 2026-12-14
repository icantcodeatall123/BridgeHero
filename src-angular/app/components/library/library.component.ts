/**
 * Bridge Catalog Manager - Library Component
 * Main UI for browsing and managing local chart library
 */

import { Component, OnInit, OnDestroy, inject, signal, computed, effect, untracked, ViewChild, ElementRef, AfterViewInit, Injector } from '@angular/core'
import { DecimalPipe } from '@angular/common'
import { FormsModule, ReactiveFormsModule, FormControl } from '@angular/forms'
import { Router } from '@angular/router'
import { DomSanitizer, SafeHtml } from '@angular/platform-browser'
import { Subject, debounceTime, distinctUntilChanged } from 'rxjs'
import { Difficulty, Instrument } from 'scan-chart'
import { ChartRecord, CatalogStats, DuplicatesSummary, ScanProgress, CatalogFilter, ScanResult } from '../../../../src-shared/interfaces/catalog.interface.js'
import { ChartData } from '../../../../src-shared/interfaces/search.interface.js'
import { CatalogService } from '../../core/services/catalog.service'
import { ArtStudioService } from '../../core/services/art-studio.service'
import { SettingsService } from '../../core/services/settings.service'
import { ChartSidebarPreviewComponent } from '../browse/chart-sidebar/chart-sidebar-preview/chart-sidebar-preview.component'
import { PageHeaderComponent } from '../shared/page-header/page-header.component'
import { difficulties, instruments, shortInstrumentDisplay, difficultyDisplay } from '../../../../src-shared/UtilFunctions.js'
import { environment } from '../../../environments/environment'
import { rangeKeys, withKeys } from '../../core/range-select'

@Component({
	selector: 'app-library',
	standalone: true,
	imports: [FormsModule, ReactiveFormsModule, DecimalPipe, ChartSidebarPreviewComponent, PageHeaderComponent],
	templateUrl: './library.component.html',
	host: { class: 'flex min-h-0 flex-1 flex-col' },
	styles: [`
		.copyable { user-select: text; }

		/* ── The song list ── */
		.lib-table td { font-size: .8125rem; }
		/* The list keeps its dense rows but starts on the panel gutter (0.75rem), so the tick boxes stand under the
		   More-filters labels and over the prompt bar's sentence, as the lists of the other tabs do. */
		.lib-table :is(th, td):first-child { padding-inline-start: .75rem; }
		/* Sortable column heads keep the menu capitals of the header row; the sorted one is lit. */
		.lib-sort-btn {
			display: inline-flex; align-items: center; gap: .3rem; cursor: pointer;
			text-transform: inherit; letter-spacing: inherit;
			transition: color 150ms ease-out;
		}
		.lib-sort-btn:hover, .lib-sort-btn.is-sorted { color: var(--color-base-content); }
		.lib-sort-btn .bi { font-size: .625rem; color: var(--color-primary); }

		/* Instrument keycaps: tiny metal plates in menu capitals. A 1rem key every 1.25rem (the gap is in the
		   template) with its rim drawn inside: whole device pixels at 100, 125, 150 and 200% scaling, so every key
		   in a row is the same width and neighbours never share a rim. */
		.inst {
			display: inline-grid; place-items: center; flex-shrink: 0; min-width: 1rem; height: 1.25rem; padding: 0 .1875rem;
			border-radius: .3rem;
			background: linear-gradient(to bottom, var(--plate-hi), var(--plate));
			box-shadow: inset 0 1px 0 var(--trim-hi), inset 0 0 0 1px var(--hairline), 0 1px 1px rgb(0 0 0 / .3);
			font-family: var(--font-menu); font-size: .75rem; font-weight: 700; letter-spacing: .03em; line-height: 1;
			color: color-mix(in oklab, var(--color-base-content) 88%, transparent);
		}
		/* Guitar difficulties: charted letters lit, the rest dimmed. (Not .diff: daisyUI owns that name.) */
		.lib-diff { font-family: var(--font-menu); font-size: .8125rem; font-weight: 700; letter-spacing: .14em; white-space: nowrap; }
		.lib-diff-off { opacity: .22; }

		/* Asset gems: hovering says what a click does (an empty socket lights to add, a lit note turns red before delete). */
		.gem-btn .gem { transition: background-color 150ms ease-out, box-shadow 150ms ease-out, transform 150ms ease-out; }
		.gem-btn:hover .gem-miss, .gem-btn:focus-visible .gem-miss {
			box-shadow: inset 0 0 0 1.5px var(--color-primary);
			transform: scale(1.15);
		}
		.gem-btn:hover .gem-hit, .gem-btn:focus-visible .gem-hit {
			background: var(--color-error);
			box-shadow: inset 0 0 0 1px color-mix(in oklab, black 30%, var(--color-error));
		}

		/* Row actions sit back until their row is hovered, focused or selected (0.55 keeps the icons at 3:1 on Soundcheck). */
		.lib-row-actions { opacity: .55; transition: opacity 150ms ease-out; }
		/* The play triangle fills half the box the other three icons fill: drawn larger so the four carry one weight. */
		.lib-row-actions .bi-play-fill { font-size: 1.3em; }
		tr:hover .lib-row-actions, tr:focus-within .lib-row-actions, tr.is-selected .lib-row-actions { opacity: 1; }
		.lib-trash:hover { color: var(--color-error); }

		/* Placeholder rows (loading, no results) are not songs: no plate, no hover wash. */
		.lib-empty-row > td, .lib-empty-row:hover > td { background: transparent; }
		.lib-end {
			font-family: var(--font-menu); font-weight: 600; text-transform: uppercase; letter-spacing: .08em;
			color: color-mix(in oklab, var(--color-base-content) 62%, transparent);
		}

		/* ── Filters ── */
		.lib-toggle[aria-expanded='true'] {
			--btn-bg: color-mix(in oklab, var(--color-primary) 18%, var(--color-base-100));
			--btn-border: color-mix(in oklab, var(--color-primary) 55%, transparent);
			background-image: linear-gradient(to bottom, color-mix(in oklab, var(--color-primary) 16%, transparent), transparent);
		}
		.lib-pill {
			display: inline-grid; place-items: center; min-width: 1.125rem; height: 1.125rem; padding: 0 .3rem;
			border-radius: 999px;
			background: var(--color-primary); color: var(--color-primary-content);
			font-size: .6875rem; font-variant-numeric: tabular-nums; letter-spacing: 0;
		}
		/* Label voice (as the sort strip's "Sort"): filter captions and the caption in front of the quick filters. */
		.lib-label, .lib-strip-label {
			font-family: var(--font-menu); font-size: .75rem; font-weight: 700; text-transform: uppercase; letter-spacing: .07em;
			color: color-mix(in oklab, var(--color-base-content) 62%, transparent);
		}
		.lib-strip-label { display: inline-flex; align-items: center; gap: .45rem; }
		/* Quick-filter segments: label in menu capitals, the count beside it in lining figures. */
		.lib-chip { gap: .5rem; }
		.lib-count {
			font-variant-numeric: tabular-nums; font-weight: 600; letter-spacing: .02em;
			opacity: .6; transition: opacity 150ms ease-out;
		}
		.lib-chip:hover .lib-count, .lib-chip.btn-active .lib-count { opacity: .95; }

		/* ── Prompt bar ── */
		.prompt-bar.lib-armed { border-color: color-mix(in oklab, var(--color-primary) 38%, transparent); }
		.lib-divider { align-self: stretch; width: 1px; margin: .3rem .25rem; background: var(--hairline); }
		.lib-danger:hover { color: var(--color-error); --btn-border: color-mix(in oklab, var(--color-error) 45%, transparent); }

		/* ── Notices and wells (empty states use the shared .empty-state) ── */
		.lib-alert {
			border-radius: var(--radius-box);
			border: 1px solid color-mix(in oklab, var(--color-error) 40%, transparent);
			background: color-mix(in oklab, var(--color-error) 10%, transparent);
		}
		.lib-well {
			border-radius: var(--radius-box);
			border: 1px solid var(--hairline);
			background: var(--well);
			box-shadow: inset 0 1px 3px rgb(0 0 0 / .35);
		}
		/* Album-art preview: a small plate hung on its gem while the gem is hovered. */
		.lib-art { position: relative; display: inline-block; }
		.lib-pop {
			display: none; position: absolute; top: 100%; left: 50%; translate: -50% 0; z-index: 20;
			width: max-content; margin-block: .25rem; padding: .25rem; text-align: left; pointer-events: none;
			border-radius: var(--radius-box);
			border: 1px solid var(--hairline);
			background: var(--plate-hi);
			box-shadow: inset 0 1px 0 var(--trim-hi), 0 14px 30px -12px rgb(0 0 0 / .7);
		}
		.lib-art:hover .lib-pop { display: block; }
		/* Anchored to the gem and taken out of the list's scroll box, which used to cut it off on the lower rows:
		   it drops below the gem and flips above it when the window has no room below. */
		@supports (position-area: bottom) and (anchor-scope: --lib-art) {
			.lib-art { anchor-name: --lib-art; anchor-scope: --lib-art; }
			.lib-pop {
				position: fixed; inset: auto; translate: none;
				position-anchor: --lib-art; position-area: bottom; position-try-fallbacks: flip-block;
			}
		}
		.lib-dialog-title {
			font-family: var(--font-menu); font-size: 1.25rem; font-weight: 700; text-transform: uppercase; letter-spacing: .04em; line-height: 1.15;
		}
		.lib-dupe-list {
			max-height: 14rem; overflow-y: auto; border-radius: var(--radius-box);
			border: 1px solid color-mix(in oklab, var(--color-base-content) 10%, transparent);
		}
		.lib-dupe-list li { display: grid; gap: .125rem; padding: .5rem .75rem; font-size: .875rem; min-width: 0; }
		.lib-dupe-list li + li { border-top: 1px solid color-mix(in oklab, var(--color-base-content) 6%, transparent); }

		@media (prefers-reduced-motion: reduce) {
			.gem-btn .gem, .lib-row-actions, .lib-sort-btn, .lib-count { transition: none; }
			.gem-btn:hover .gem-miss, .gem-btn:focus-visible .gem-miss { transform: none; }
		}
	`],
})
export class LibraryComponent implements OnInit, OnDestroy, AfterViewInit {
	private catalogService = inject(CatalogService)
	private artStudioService = inject(ArtStudioService)
	settingsService = inject(SettingsService)
	private router = inject(Router)
	private sanitizer = inject(DomSanitizer)
	private injector = inject(Injector)

	private searchSubject = new Subject<string>()
	private intersectionObserver: IntersectionObserver | null = null

	// Helper functions for template
	shortInstrumentDisplay = shortInstrumentDisplay
	difficultyDisplay = difficultyDisplay

	// Sentinel element for infinite scroll
	@ViewChild('scrollSentinel') scrollSentinel!: ElementRef<HTMLDivElement>
	@ViewChild('previewModal') previewModal!: ElementRef<HTMLDialogElement>
	@ViewChild('chartPreview') chartPreview!: ChartSidebarPreviewComponent

	// Data (signals from service)
	charts = signal<ChartRecord[]>([])
	stats = signal<CatalogStats | null>(null)
	scanProgress = signal<ScanProgress | null>(null)
	filter = signal<CatalogFilter>({
		sortBy: 'artist',
		sortDirection: 'asc',
	})

	// Pagination state from service
	totalFilteredCount = signal<number>(0)
	hasMore = signal<boolean>(false)
	isLoadingMore = signal<boolean>(false)

	// UI State
	isLoading = signal(false)
	selectedIds = signal<Set<number>>(new Set())
	searchQuery = signal('')
	editingChart = signal<ChartRecord | null>(null)
	showFiltersExpanded = signal(false)
	showDeleteConfirm = signal(false)
	chartToDelete = signal<ChartRecord | null>(null)
	deleteError = signal<string | null>(null)
	hoveredChartId = signal<number | null>(null)

	// Bulk delete modal state
	showBulkDeleteConfirm = signal(false)

	// Asset delete modal state
	showAssetDeleteConfirm = signal(false)
	assetDeleteChart = signal<ChartRecord | null>(null)
	assetDeleteType = signal<'Video' | 'Background' | 'Album Art' | 'Lyrics' | null>(null)

	// Scan controls and the outcome of the last scan started from this tab
	isCancellingScan = signal(false)
	lastScanResult = signal<ScanResult | null>(null)
	lastScanCancelled = signal(false)
	lastScanFailed = signal(false)

	/** Guitar difficulty slots, in order, for the table's difficulty column. */
	readonly diffSlots = [
		{ key: 'e', label: 'E', name: 'Easy' },
		{ key: 'm', label: 'M', name: 'Medium' },
		{ key: 'h', label: 'H', name: 'Hard' },
		{ key: 'x', label: 'X', name: 'Expert' },
	]

	// Duplicates tracking
	showDuplicatesOnly = signal(false)
	duplicateKeys = signal<Set<string>>(new Set())  // Set of "artist|name" keys that have duplicates
	/** Duplicated songs across the whole library (every page, loaded or not). Null until the first check returns. */
	libraryDuplicates = signal<DuplicatesSummary | null>(null)
	showEraseDuplicatesConfirm = signal(false)
	isErasingDuplicates = signal(false)
	/** Extra copies that erasing duplicates would move to the Recycle Bin. */
	eraseCount = computed(() => this.libraryDuplicates()?.extras.length ?? 0)

	// Album art preview cache (path -> dataUrl)
	albumArtCache = signal<Map<string, string | null>>(new Map())
	loadingArtPaths = signal<Set<string>>(new Set())

	// Filter dropdown options
	artistOptions = signal<string[]>([])
	charterOptions = signal<string[]>([])
	genreOptions = signal<string[]>([])
	albumOptions = signal<string[]>([])

	// Chart preview state
	previewLoading = signal(false)
	previewError = signal<string | null>(null)
	previewChartData = signal<ChartData | null>(null)
	instrumentDropdown = new FormControl<Instrument>('guitar', { nonNullable: true })
	difficultyDropdown = new FormControl<Difficulty>('expert', { nonNullable: true })

	// Computed properties
	allSelected = computed(() => {
		const displayedCharts = this.displayedCharts()
		const selectedIds = this.selectedIds()
		return displayedCharts.length > 0 && displayedCharts.every(c => selectedIds.has(c.id))
	})

	selectedCharts = computed(() => {
		const ids = [...this.selectedIds()]
		return this.catalogService.getChartsByIds(ids)
	})

	hasActiveFilters = computed(() => {
		const f = this.filter()
		return !!(
			f.search ||
			f.artist ||
			f.charter ||
			f.genre ||
			f.chartType ||
			f.hasVideo !== undefined ||
			f.hasBackground !== undefined ||
			f.hasAlbumArt !== undefined ||
			f.hasLyrics !== undefined ||
			f.hasGuitar !== undefined ||
			f.hasBass !== undefined ||
			f.hasDrums !== undefined ||
			f.hasKeys !== undefined ||
			f.hasVocals !== undefined ||
			f.guitarDiff ||
			f.bassDiff ||
			f.drumsDiff ||
			f.keysDiff
		)
	})

	missingVideoCount = computed(() => {
		const s = this.stats()
		return s ? s.totalCharts - s.withVideo : 0
	})

	missingBackgroundCount = computed(() => {
		const s = this.stats()
		return s ? s.totalCharts - s.withBackground : 0
	})

	missingAlbumArtCount = computed(() => {
		const s = this.stats()
		return s ? s.totalCharts - s.withAlbumArt : 0
	})

	missingLyricsCount = computed(() => {
		const s = this.stats()
		return s ? s.totalCharts - s.withLyrics : 0
	})

	scanProgressPercent = computed(() => {
		const progress = this.scanProgress()
		if (!progress || progress.total === 0) return 0
		return Math.round((progress.current / progress.total) * 100)
	})

	isScanning = computed(() => {
		const progress = this.scanProgress()
		return progress !== null &&
			progress.phase !== 'complete' &&
			progress.phase !== 'error'
	})

	/** The header's star-power tube: a sweep while folders are discovered, the scanned share while scanning, none when idle. */
	headerProgress = computed((): number | null | undefined => {
		if (!this.isScanning()) return undefined
		const progress = this.scanProgress()
		if (progress?.phase === 'scanning' && progress.total > 0) return progress.current / progress.total
		return null
	})

	/** Filters set in the "More filters" panel, so its toggle can say how many are on while it is closed. */
	extraFilterCount = computed(() => {
		const f = this.filter()
		return [f.genre, f.hasGuitar, f.guitarDiff, f.hasBass, f.hasDrums, f.hasKeys].filter(v => v !== undefined).length
	})

	/** One line about the last scan started here, shown next to the Scan button. */
	scanSummary = computed((): string | null => {
		if (this.lastScanFailed()) return 'The scan could not run. Check that your library folders in Settings still exist, then scan again.'
		if (this.lastScanCancelled()) return 'Scan cancelled. Charts scanned before that are saved.'
		const result = this.lastScanResult()
		if (!result) return null
		const seconds = (result.duration / 1000).toFixed(1)
		return `Scan finished in ${seconds} s: ${result.added.toLocaleString()} added, ${result.removed.toLocaleString()} removed.`
	})

	scanErrorCount = computed(() => this.lastScanResult()?.errors.length ?? 0)

	scanErrorsTitle = computed(() => {
		const errors = this.lastScanResult()?.errors ?? []
		const lines = errors.slice(0, 10).map(e => (e.path ? `${e.path}: ${e.error}` : e.error))
		if (errors.length > 10) lines.push(`and ${errors.length - 10} more`)
		return lines.join('\n')
	})

	/** What deleting an asset does to the files, for its confirmation. Asset deletes skip the Recycle Bin. */
	assetDeleteNote = computed(() => {
		switch (this.assetDeleteType()) {
			case 'Video':
				return 'The video file is deleted from the chart, not moved to the Recycle Bin.'
			case 'Background':
			case 'Album Art':
				return 'The image file is deleted from the chart, not moved to the Recycle Bin.'
			case 'Lyrics':
				return 'The lyrics are removed from the chart file. This cannot be undone.'
			default:
				return ''
		}
	})

	duplicateCount = computed(() => {
		// Every copy of every duplicated song in the whole library, once that is known.
		const lib = this.libraryDuplicates()
		if (lib) return lib.songs + lib.extras.length
		let count = 0
		const charts = this.charts()
		for (const chart of charts) {
			if (this.isDuplicate(chart)) {
				count++
			}
		}
		return count
	})

	displayedCharts = computed(() => {
		const charts = this.charts()
		if (this.showDuplicatesOnly()) {
			return charts.filter(c => this.isDuplicate(c))
		}
		return charts
	})

	constructor() {
		// Effect to react to charts changes and compute duplicates
		effect(() => {
			const charts = this.catalogService.charts()
			this.charts.set(charts)
			this.computeDuplicates(charts)
		})

		// Effect to react to stats changes
		effect(() => {
			this.stats.set(this.catalogService.stats())
		})

		// Recheck duplicates across the whole library whenever the library changes (scans, deletes, downloads).
		effect(() => {
			this.catalogService.stats()
			untracked(() => void this.refreshLibraryDuplicates())
		})

		// Effect to react to scanProgress changes
		effect(() => {
			this.scanProgress.set(this.catalogService.scanProgress())
		})

		// Effect to react to isLoading changes
		effect(() => {
			this.isLoading.set(this.catalogService.isLoading())
		})

		// Effect to react to filter changes
		effect(() => {
			this.filter.set(this.catalogService.filter())
		})

		// Effects for pagination state
		effect(() => {
			this.totalFilteredCount.set(this.catalogService.totalFilteredCount())
		})

		effect(() => {
			this.hasMore.set(this.catalogService.hasMore())
		})

		effect(() => {
			this.isLoadingMore.set(this.catalogService.isLoadingMore())
		})

		// Debounced search
		this.searchSubject.pipe(
			debounceTime(300),
			distinctUntilChanged(),
		).subscribe(query => {
			this.catalogService.search(query)
		})
	}

	ngAfterViewInit(): void {
		this.setupIntersectionObserver()

		// Re-observe sentinel when charts data changes (sentinel may not exist initially).
		// effect() outside the constructor needs the injector passed in, or it throws NG0203.
		effect(() => {
			const chartsLength = this.charts().length
			// Use setTimeout to ensure DOM has updated
			if (chartsLength > 0) {
				setTimeout(() => this.observeSentinel(), 0)
			}
		}, { injector: this.injector })
	}

	ngOnDestroy(): void {
		if (this.intersectionObserver) {
			this.intersectionObserver.disconnect()
		}
	}

	private setupIntersectionObserver(): void {
		// Create observer to detect when sentinel is visible
		this.intersectionObserver = new IntersectionObserver(
			(entries) => {
				const [entry] = entries
				if (entry.isIntersecting && this.hasMore() && !this.isLoadingMore() && !this.isLoading()) {
					this.loadMore()
				}
			},
			{
				root: null, // viewport
				rootMargin: '200px', // Start loading 200px before sentinel is visible
				threshold: 0,
			}
		)

		this.observeSentinel()
	}

	private observeSentinel(): void {
		// Observe the scroll sentinel if it exists
		if (this.scrollSentinel?.nativeElement && this.intersectionObserver) {
			this.intersectionObserver.observe(this.scrollSentinel.nativeElement)
		}
	}

	/**
	 * Load more charts (called by infinite scroll or button)
	 */
	async loadMore(): Promise<void> {
		await this.catalogService.loadMoreCharts()
	}

	ngOnInit(): void {
		// Load filter options
		this.loadFilterOptions()
	}

	async loadFilterOptions(): Promise<void> {
		const [artists, charters, genres, albums] = await Promise.all([
			this.catalogService.getDistinctValues('artist'),
			this.catalogService.getDistinctValues('charter'),
			this.catalogService.getDistinctValues('genre'),
			this.catalogService.getDistinctValues('album'),
		])
		this.artistOptions.set(artists)
		this.charterOptions.set(charters)
		this.genreOptions.set(genres)
		this.albumOptions.set(albums)
	}

	toggleFilters(): void {
		this.showFiltersExpanded.update(v => !v)
	}

	// Navigate to settings to manage folders
	goToSettings(): void {
		this.router.navigate(['/settings'])
	}

	async scanLibrary(): Promise<void> {
		if (this.settingsService.libraryFolders.length === 0) {
			// No folders configured, navigate to settings
			this.goToSettings()
			return
		}
		this.isCancellingScan.set(false)
		this.lastScanResult.set(null)
		this.lastScanCancelled.set(false)
		this.lastScanFailed.set(false)
		// Set immediate loading state before async operation starts
		this.scanProgress.set({ phase: 'starting', current: 0, total: 0, message: 'Starting scan…' })

		const result = await this.catalogService.scanLibrary()

		// A scan cancelled while it is still discovering folders, or one that fails to start, ends without a
		// "complete" event. Clear the leftover progress so the tab leaves its scanning state, and reload.
		const leftover = this.catalogService.scanProgress()
		if (leftover && leftover.phase !== 'complete' && leftover.phase !== 'error') {
			this.catalogService.scanProgress.set(null)
			await Promise.all([this.catalogService.refreshCharts(), this.catalogService.refreshStats()])
		}
		this.scanProgress.set(null)

		this.lastScanCancelled.set(this.isCancellingScan())
		this.lastScanFailed.set(result === null && !this.isCancellingScan())
		this.lastScanResult.set(result)
		this.isCancellingScan.set(false)
		await this.loadFilterOptions()
	}

	/** Asks the backend to stop the running scan; charts scanned so far are kept. */
	async cancelScan(): Promise<void> {
		if (!this.isScanning() || this.isCancellingScan()) return
		this.isCancellingScan.set(true)
		try {
			await window.electron.invoke.catalogCancelScan()
		} catch (err) {
			console.error('Failed to cancel scan:', err)
			this.isCancellingScan.set(false)
		}
	}

	onSearchInput(event: Event): void {
		const query = (event.target as HTMLInputElement).value
		this.searchQuery.set(query)
		this.searchSubject.next(query)
	}

	clearSearch(): void {
		this.searchQuery.set('')
		this.searchSubject.next('')
	}

	sortBy(column: string): void {
		const currentFilter = this.filter()
		if (currentFilter.sortBy === column) {
			this.catalogService.setFilter({
				sortDirection: currentFilter.sortDirection === 'asc' ? 'desc' : 'asc',
			})
		} else {
			this.catalogService.setFilter({
				sortBy: column as CatalogFilter['sortBy'],
				sortDirection: 'asc',
			})
		}
	}

	getSortIndicator(column: string): string {
		const f = this.filter()
		if (f.sortBy !== column) return ''
		return f.sortDirection === 'asc' ? ' ▲' : ' ▼'
	}

	/** aria-sort value for a sortable column header. */
	ariaSort(column: string): 'ascending' | 'descending' | 'none' {
		const f = this.filter()
		if (f.sortBy !== column) return 'none'
		return f.sortDirection === 'asc' ? 'ascending' : 'descending'
	}

	filterByAsset(asset: 'video' | 'background' | 'albumArt' | 'lyrics', hasAsset: boolean | undefined): void {
		switch (asset) {
			case 'video':
				this.catalogService.setFilter({ hasVideo: hasAsset })
				break
			case 'background':
				this.catalogService.setFilter({ hasBackground: hasAsset })
				break
			case 'albumArt':
				this.catalogService.setFilter({ hasAlbumArt: hasAsset })
				break
			case 'lyrics':
				this.catalogService.setFilter({ hasLyrics: hasAsset })
				break
		}
	}

	filterByArtist(artist: string): void {
		this.catalogService.setFilter({ artist: artist || undefined })
	}

	filterByCharter(charter: string): void {
		this.catalogService.setFilter({ charter: charter || undefined })
	}

	filterByGenre(genre: string): void {
		this.catalogService.setFilter({ genre: genre || undefined })
	}

	filterByChartType(chartType: string): void {
		this.catalogService.setFilter({ chartType: (chartType || undefined) as 'mid' | 'chart' | undefined })
	}

	filterByInstrument(instrument: string, value: string): void {
		const hasValue = value === '' ? undefined : value === 'true'
		switch (instrument) {
			case 'guitar':
				this.catalogService.setFilter({ hasGuitar: hasValue })
				break
			case 'bass':
				this.catalogService.setFilter({ hasBass: hasValue })
				break
			case 'drums':
				this.catalogService.setFilter({ hasDrums: hasValue })
				break
			case 'keys':
				this.catalogService.setFilter({ hasKeys: hasValue })
				break
			case 'vocals':
				this.catalogService.setFilter({ hasVocals: hasValue })
				break
		}
	}

	filterByDifficulty(instrument: string, diff: string): void {
		const diffValue = (diff || undefined) as 'e' | 'm' | 'h' | 'x' | undefined
		switch (instrument) {
			case 'guitar':
				this.catalogService.setFilter({ guitarDiff: diffValue })
				break
			case 'bass':
				this.catalogService.setFilter({ bassDiff: diffValue })
				break
			case 'drums':
				this.catalogService.setFilter({ drumsDiff: diffValue })
				break
			case 'keys':
				this.catalogService.setFilter({ keysDiff: diffValue })
				break
		}
	}

	clearFilters(): void {
		this.searchQuery.set('')
		// Reset the debounced search too, or typing the same query again would be swallowed by distinctUntilChanged.
		this.searchSubject.next('')
		this.showDuplicatesOnly.set(false)
		// Every filter this tab can set. The service's clearFilters() leaves the type, lyrics, instrument and
		// difficulty filters on, so the toolbar's "Clear filters" resets them here. The sort order is kept.
		this.catalogService.setFilter({
			search: undefined,
			artist: undefined,
			charter: undefined,
			genre: undefined,
			album: undefined,
			chartType: undefined,
			hasVideo: undefined,
			hasBackground: undefined,
			hasAlbumArt: undefined,
			hasLyrics: undefined,
			hasGuitar: undefined,
			hasBass: undefined,
			hasDrums: undefined,
			hasKeys: undefined,
			hasVocals: undefined,
			guitarDiff: undefined,
			bassDiff: undefined,
			drumsDiff: undefined,
			keysDiff: undefined,
			minDifficulty: undefined,
			maxDifficulty: undefined,
			instrument: undefined,
		})
	}

	toggleSelection(chart: ChartRecord): void {
		this.selectedIds.update(ids => {
			const newIds = new Set(ids)
			if (newIds.has(chart.id)) {
				newIds.delete(chart.id)
			} else {
				newIds.add(chart.id)
			}
			return newIds
		})
	}

	/** The last row ticked or unticked: one end of a Shift-click range. */
	private selectAnchor: number | null = null

	/** A tick box click. With Shift held, every row from the last one clicked to this one takes this row's new state. */
	onSelectClick(chart: ChartRecord, event: MouseEvent): void {
		const on = (event.target as HTMLInputElement).checked
		const ids = event.shiftKey ? rangeKeys(this.displayedCharts().map(c => c.id), this.selectAnchor, chart.id) : [chart.id]
		this.selectedIds.update(set => withKeys(set, ids, on))
		this.selectAnchor = chart.id
		// Shift-click also selects the page text between the clicks: drop it.
		if (event.shiftKey) window.getSelection()?.removeAllRanges()
	}

	isSelected(chart: ChartRecord): boolean {
		return this.selectedIds().has(chart.id)
	}

	selectAll(): void {
		const displayedCharts = this.displayedCharts()
		const currentSelected = this.selectedIds()

		// Check if all displayed charts are selected
		const allDisplayedSelected = displayedCharts.every(c => currentSelected.has(c.id))

		if (allDisplayedSelected) {
			// Deselect all displayed charts
			const newSet = new Set(currentSelected)
			displayedCharts.forEach(c => newSet.delete(c.id))
			this.selectedIds.set(newSet)
		} else {
			// Select all displayed charts (keeping existing selections)
			const newSet = new Set(currentSelected)
			displayedCharts.forEach(c => newSet.add(c.id))
			this.selectedIds.set(newSet)
		}
	}

	clearSelection(): void {
		this.selectedIds.set(new Set())
	}

	openFolder(chart: ChartRecord): void {
		this.catalogService.openChartFolder(chart.id)
	}

	editChart(chart: ChartRecord): void {
		this.editingChart.set({ ...chart })
	}

	async saveChart(): Promise<void> {
		const chart = this.editingChart()
		if (!chart) return

		await this.catalogService.updateChart(chart.id, {
			name: chart.name,
			artist: chart.artist,
			album: chart.album,
			genre: chart.genre,
			year: chart.year,
			charter: chart.charter,
		})

		this.editingChart.set(null)
		await this.loadFilterOptions()
	}

	cancelEdit(): void {
		this.editingChart.set(null)
	}

	// Chart deletion
	confirmDeleteChart(chart: ChartRecord): void {
		this.chartToDelete.set(chart)
		this.showDeleteConfirm.set(true)
		this.deleteError.set(null)
	}

	cancelDelete(): void {
		this.chartToDelete.set(null)
		this.showDeleteConfirm.set(false)
		this.deleteError.set(null)
	}

	async executeDelete(): Promise<void> {
		const chart = this.chartToDelete()
		if (!chart) return

		this.deleteError.set(null)

		try {
			const result = await this.catalogService.deleteChart(chart.id)

			if (!result.success) {
				this.deleteError.set(result.error || 'Unknown error occurred')
				console.error('Deletion failed:', result.error)
				// Keep modal open to show error
				return
			}

			// Success - close modal
			this.chartToDelete.set(null)
			this.showDeleteConfirm.set(false)
			this.selectedIds.set(new Set())
		} catch (err) {
			this.deleteError.set(`Could not move the chart to the Recycle Bin: ${err instanceof Error ? err.message : String(err)}`)
			console.error('Deletion exception:', err)
		}
	}

	deleteSelectedCharts(): void {
		const ids = this.selectedIds()
		if (ids.size === 0) return
		this.showBulkDeleteConfirm.set(true)
	}

	cancelBulkDelete(): void {
		this.showBulkDeleteConfirm.set(false)
	}

	async executeBulkDelete(): Promise<void> {
		const ids = this.selectedIds()
		if (ids.size === 0) return

		this.deleteError.set(null)
		this.showBulkDeleteConfirm.set(false)

		try {
			const result = await this.catalogService.deleteCharts([...ids])

			if (result.failed > 0) {
				const total = result.success + result.failed
				const moved = result.success > 0 ? ` The other ${result.success} were moved.` : ''
				this.deleteError.set(`${result.failed} of ${total} charts could not be moved to the Recycle Bin.${moved}\n${result.errors.join('\n')}`)
				console.error('Batch deletion errors:', result.errors)
			}

			this.selectedIds.set(new Set())
		} catch (err) {
			this.deleteError.set(`Could not move the charts to the Recycle Bin: ${err instanceof Error ? err.message : String(err)}`)
			console.error('Batch deletion exception:', err)
		}
	}

	dismissError(): void {
		this.deleteError.set(null)
	}

	// Format difficulty levels for display
	formatDiffs(diffs: string): string {
		if (!diffs) return '-'
		return diffs.split(',').map(d => {
			switch (d) {
				case 'e': return 'E'
				case 'm': return 'M'
				case 'h': return 'H'
				case 'x': return 'X'
				default: return d.toUpperCase()
			}
		}).join('')
	}

	hasDiff(diffs: string, key: string): boolean {
		return !!diffs && diffs.split(',').includes(key)
	}

	/** Tooltip for the guitar difficulty column, e.g. "Guitar: Hard, Expert". */
	diffTitle(diffs: string): string {
		if (!diffs) return 'Guitar: not charted'
		const names = this.diffSlots.filter(d => this.hasDiff(diffs, d.key)).map(d => d.name)
		return `Guitar: ${names.length ? names.join(', ') : diffs}`
	}

	// Asset deletion methods
	deleteVideo(chart: ChartRecord): void {
		this.confirmAssetDelete(chart, 'Video')
	}

	deleteBackground(chart: ChartRecord): void {
		this.confirmAssetDelete(chart, 'Background')
	}

	deleteAlbumArt(chart: ChartRecord): void {
		this.confirmAssetDelete(chart, 'Album Art')
	}

	deleteLyrics(chart: ChartRecord): void {
		this.confirmAssetDelete(chart, 'Lyrics')
	}

	confirmAssetDelete(chart: ChartRecord, type: 'Video' | 'Background' | 'Album Art' | 'Lyrics'): void {
		this.assetDeleteChart.set(chart)
		this.assetDeleteType.set(type)
		this.showAssetDeleteConfirm.set(true)
	}

	cancelAssetDelete(): void {
		this.assetDeleteChart.set(null)
		this.assetDeleteType.set(null)
		this.showAssetDeleteConfirm.set(false)
	}

	async executeAssetDelete(): Promise<void> {
		const chart = this.assetDeleteChart()
		const type = this.assetDeleteType()
		if (!chart || !type) return

		this.showAssetDeleteConfirm.set(false)

		try {
			let result: { success: boolean; error?: string }

			switch (type) {
				case 'Video':
					result = await window.electron.invoke.videoDeleteFromChart(chart.id)
					break
				case 'Background':
					result = await window.electron.invoke.artDeleteBackground(chart.id)
					break
				case 'Album Art':
					result = await window.electron.invoke.artDeleteAlbumArt(chart.id)
					break
				case 'Lyrics':
					result = await window.electron.invoke.lyricsDelete(chart.id)
					break
			}

			if (result.success) {
				await this.catalogService.refreshCharts()
				await this.catalogService.refreshStats()
			} else {
				this.deleteError.set(result.error || `Failed to delete ${type.toLowerCase()}`)
			}
		} catch (err) {
			this.deleteError.set(`Could not delete the ${type.toLowerCase()}: ${err}`)
		} finally {
			this.assetDeleteChart.set(null)
			this.assetDeleteType.set(null)
		}
	}

	// Navigation methods - go to specific tabs with chart pre-selected
	goToVideo(chart: ChartRecord): void {
		// Store selected chart info for video tab to pick up
		sessionStorage.setItem('selectedChartForVideo', JSON.stringify({
			id: chart.id,
			name: chart.name,
			artist: chart.artist,
			path: chart.path,
			songLength: chart.songLength,
		}))
		this.router.navigate(['/video-sync'])
	}

	goToArt(chart: ChartRecord, type: 'album' | 'background'): void {
		sessionStorage.setItem('selectedChartForArt', JSON.stringify({
			id: chart.id,
			name: chart.name,
			artist: chart.artist,
			album: chart.album,
			path: chart.path,
			type,
		}))
		this.router.navigate(['/art-studio'])
	}

	goToLyrics(chart: ChartRecord): void {
		sessionStorage.setItem('selectedChartForLyrics', JSON.stringify({
			id: chart.id,
			name: chart.name,
			artist: chart.artist,
			album: chart.album,
			path: chart.path,
			chartType: chart.chartType,
		}))
		this.router.navigate(['/lyrics'])
	}

	// ==================== Duplicates Detection ====================

	/** The key two charts share when they are the same song (matches duplicate_key in the catalog). */
	private duplicateKey(artist: string, name: string): string | null {
		const n = (name || '').trim().toLowerCase()
		return n ? `${(artist || '').trim().toLowerCase()}|${n}` : null
	}

	private computeDuplicates(charts: ChartRecord[]): void {
		// Once the whole-library check has answered, its songs are the duplicates, even when the other copy is not loaded yet.
		const lib = this.libraryDuplicates()
		if (lib) {
			this.duplicateKeys.set(new Set(lib.extras.map(e => this.duplicateKey(e.artist, e.name)).filter((k): k is string => k !== null)))
			return
		}
		// Count occurrences of each artist+name combo (case insensitive)
		const counts = new Map<string, number>()

		for (const chart of charts) {
			const key = this.duplicateKey(chart.artist, chart.name)
			if (key) counts.set(key, (counts.get(key) || 0) + 1)
		}

		// Store keys that have more than one occurrence
		const newDuplicateKeys = new Set<string>()
		for (const [key, count] of counts) {
			if (count > 1) {
				newDuplicateKeys.add(key)
			}
		}
		this.duplicateKeys.set(newDuplicateKeys)
	}

	isDuplicate(chart: ChartRecord): boolean {
		const key = this.duplicateKey(chart.artist, chart.name)
		return key !== null && this.duplicateKeys().has(key)
	}

	async refreshLibraryDuplicates(): Promise<void> {
		try {
			this.libraryDuplicates.set(await this.catalogService.findDuplicates())
		} catch (err) {
			console.error('Failed to check the library for duplicates:', err)
			this.libraryDuplicates.set(null)
		}
		this.computeDuplicates(this.charts())
	}

	async confirmEraseDuplicates(): Promise<void> {
		await this.refreshLibraryDuplicates()
		if (this.eraseCount() > 0) this.showEraseDuplicatesConfirm.set(true)
	}

	cancelEraseDuplicates(): void {
		this.showEraseDuplicatesConfirm.set(false)
	}

	async executeEraseDuplicates(): Promise<void> {
		this.deleteError.set(null)
		this.isErasingDuplicates.set(true)
		try {
			const result = await this.catalogService.eraseDuplicates()
			if (result.failed > 0 || (result.success === 0 && result.errors.length > 0)) {
				const total = result.success + result.failed
				const moved = result.success > 0 ? ` The other ${result.success} were moved.` : ''
				this.deleteError.set(`${result.failed} of ${total} duplicate copies could not be moved to the Recycle Bin.${moved}\n${result.errors.join('\n')}`)
			}
			this.selectedIds.set(new Set())
		} finally {
			this.isErasingDuplicates.set(false)
			this.showEraseDuplicatesConfirm.set(false)
			await this.refreshLibraryDuplicates()
		}
	}

	toggleDuplicatesFilter(): void {
		this.showDuplicatesOnly.update(v => !v)
	}

	// ==================== Charter Name Rendering ====================

	renderCharterName(charter: string | null): SafeHtml {
		if (!charter) return ''

		// Parse <color=X>text</color> or <color=#XXXXXX>text</color> tags
		let result = charter

		// Handle <color=name>text</color> and <color=#hex>text</color>
		result = result.replace(/<color=([^>]+)>([^<]*)<\/color>/gi, (_, color, text) => {
			// Sanitize color value - only allow valid color names or hex codes
			const safeColor = this.sanitizeColor(color)
			return `<span style="color: ${safeColor}">${this.escapeHtml(text)}</span>`
		})

		// Handle unclosed color tags like <color=orange>text (rest of string)
		result = result.replace(/<color=([^>]+)>([^<]*)/gi, (_, color, text) => {
			const safeColor = this.sanitizeColor(color)
			return `<span style="color: ${safeColor}">${this.escapeHtml(text)}</span>`
		})

		// Remove any remaining HTML tags for safety
		result = result.replace(/<(?!\/?span)[^>]+>/g, '')

		return this.sanitizer.bypassSecurityTrustHtml(result)
	}

	private sanitizeColor(color: string): string {
		// Allow hex colors
		if (/^#[0-9A-Fa-f]{3,8}$/.test(color)) {
			return color
		}

		// Allow common color names
		const validColors = [
			'red', 'orange', 'yellow', 'green', 'blue', 'purple', 'pink', 'cyan',
			'magenta', 'white', 'black', 'gray', 'grey', 'lime', 'aqua', 'navy',
			'teal', 'olive', 'maroon', 'silver', 'gold', 'coral', 'crimson',
		]

		if (validColors.includes(color.toLowerCase())) {
			return color.toLowerCase()
		}

		// Default to inherit if color is invalid
		return 'inherit'
	}

	private escapeHtml(text: string): string {
		return text
			.replace(/&/g, '&amp;')
			.replace(/</g, '&lt;')
			.replace(/>/g, '&gt;')
			.replace(/"/g, '&quot;')
			.replace(/'/g, '&#039;')
	}

	/**
	 * Strip HTML tags from charter names for dropdown display
	 */
	stripHtmlTags(text: string): string {
		if (!text) return ''
		// Remove <color=X>...</color> tags and any other HTML
		return text
			.replace(/<color=[^>]*>/gi, '')
			.replace(/<\/color>/gi, '')
			.replace(/<[^>]*>/g, '')
	}

	/**
	 * Get album art URL for a chart - returns cached data URL or triggers load
	 */
	getAlbumArtUrl(chart: ChartRecord): string | null {
		if (!chart.hasAlbumArt) return null

		// Return cached if available
		const cache = this.albumArtCache()
		if (cache.has(chart.path)) {
			return cache.get(chart.path) || null
		}

		// Trigger async load if not already loading
		const loading = this.loadingArtPaths()
		if (!loading.has(chart.path)) {
			this.loadAlbumArt(chart.path)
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

	// Helper method for ngModel binding on editingChart
	updateEditingChart(field: keyof ChartRecord, value: any): void {
		this.editingChart.update(chart => {
			if (!chart) return null
			return { ...chart, [field]: value }
		})
	}

	// ==================== Chart Preview ====================

	/**
	 * Get list of instruments available for the preview chart
	 */
	previewInstrumentsList = computed((): Instrument[] => {
		const chart = this.previewChartData()
		if (!chart) return []

		const noteCounts = chart.notesData?.noteCounts ?? []
		const availableInstruments = noteCounts
			.filter(nc => nc.count > 0)
			.map(nc => nc.instrument)

		// Return unique instruments sorted by standard order
		return [...new Set(availableInstruments)].sort(
			(a, b) => instruments.indexOf(a) - instruments.indexOf(b)
		)
	})

	/**
	 * Get list of difficulties available for the selected instrument
	 */
	previewDifficultiesList = computed((): Difficulty[] => {
		const chart = this.previewChartData()
		if (!chart) return []

		const noteCounts = chart.notesData?.noteCounts ?? []
		const selectedInstrument = this.instrumentDropdown.value

		const availableDifficulties = noteCounts
			.filter(nc => nc.instrument === selectedInstrument && nc.count > 0)
			.map(nc => nc.difficulty)

		// Return unique difficulties sorted by standard order
		return [...new Set(availableDifficulties)].sort(
			(a, b) => difficulties.indexOf(a) - difficulties.indexOf(b)
		)
	})

	/**
	 * Open the chart preview modal for a library chart
	 * Searches Chorus Encore to find the matching chart data
	 */
	async openChartPreview(chart: ChartRecord): Promise<void> {
		this.previewLoading.set(true)
		this.previewError.set(null)
		this.previewChartData.set(null)

		// Show the modal immediately with loading state
		this.previewModal?.nativeElement?.showModal()

		try {
			// Search Chorus Encore for matching chart
			const searchQuery = `${chart.artist} ${chart.name}`.trim()

			// Use advanced search for more precise matching
			const response = await fetch(`${environment.apiUrl}/search`, {
				method: 'POST',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({
					search: searchQuery,
					per_page: 50,
					page: 1,
					source: 'bridge',
				}),
			})

			if (!response.ok) {
				throw new Error('Failed to search Chorus Encore')
			}

			const result = await response.json()
			const charts: ChartData[] = result.data || []

			// Find the best matching chart (by artist, name, and optionally charter)
			const artistLower = (chart.artist || '').toLowerCase().trim()
			const nameLower = (chart.name || '').toLowerCase().trim()
			const charterLower = this.stripHtmlTags(chart.charter || '').toLowerCase().trim()

			let matchedChart = charts.find(c =>
				(c.artist || '').toLowerCase().trim() === artistLower &&
				(c.name || '').toLowerCase().trim() === nameLower &&
				this.stripHtmlTags(c.charter || '').toLowerCase().trim() === charterLower
			)

			// If no exact match with charter, try just artist + name
			if (!matchedChart) {
				matchedChart = charts.find(c =>
					(c.artist || '').toLowerCase().trim() === artistLower &&
					(c.name || '').toLowerCase().trim() === nameLower
				)
			}

			if (!matchedChart) {
				throw new Error('Chart not found on Chorus Encore. The preview is only available for charts that are on the online database.')
			}

			this.previewChartData.set(matchedChart)

			// Set default instrument and difficulty based on what's available
			const availableInstruments = this.previewInstrumentsList()
			if (availableInstruments.length > 0 && !availableInstruments.includes(this.instrumentDropdown.value)) {
				this.instrumentDropdown.setValue(availableInstruments[0])
			}

			const availableDifficulties = this.previewDifficultiesList()
			if (availableDifficulties.length > 0 && !availableDifficulties.includes(this.difficultyDropdown.value)) {
				this.difficultyDropdown.setValue(availableDifficulties[0])
			}
		} catch (err) {
			this.previewError.set(err instanceof Error ? err.message : 'Failed to load chart preview')
		} finally {
			this.previewLoading.set(false)
		}
	}

	/**
	 * Close the preview modal and clean up
	 */
	closeChartPreview(): void {
		this.chartPreview?.endChartPreview()
		this.previewChartData.set(null)
		this.previewError.set(null)
		this.previewModal?.nativeElement?.close()
	}

	/**
	 * Called when instrument dropdown changes in preview
	 */
	onPreviewInstrumentChange(): void {
		// Update difficulty if current one is not available for new instrument
		const availableDifficulties = this.previewDifficultiesList()
		if (availableDifficulties.length > 0 && !availableDifficulties.includes(this.difficultyDropdown.value)) {
			this.difficultyDropdown.setValue(availableDifficulties[0])
		}
		// Use setTimeout to ensure Angular has propagated the new input values to the child
		setTimeout(() => this.chartPreview?.resetChartPreview(), 0)
	}

	/**
	 * Called when difficulty dropdown changes in preview
	 */
	onPreviewDifficultyChange(): void {
		// Use setTimeout to ensure Angular has propagated the new input values to the child
		setTimeout(() => this.chartPreview?.resetChartPreview(), 0)
	}
}
