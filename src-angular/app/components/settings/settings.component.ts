import { Component, ElementRef, OnInit, ViewChild, computed, inject, signal } from '@angular/core'
import { ReactiveFormsModule, FormsModule, FormControl } from '@angular/forms'
import { NgClass } from '@angular/common'

import _ from 'lodash'
import { SettingsService } from 'src-angular/app/core/services/settings.service'
import { themes } from 'src-shared/Settings'

import { MarqueeComponent } from '../shared/marquee/marquee.component'

type SectionId = 'library' | 'downloads' | 'setlists' | 'appearance' | 'updates' | 'about'

@Component({
	selector: 'app-settings',
	standalone: true,
	imports: [ReactiveFormsModule, FormsModule, NgClass, MarqueeComponent],
	templateUrl: './settings.component.html',
	host: { class: 'flex flex-col flex-1 min-h-0' },
	styles: `
		.field {
			display: grid;
			grid-template-columns: minmax(0, 14rem) minmax(0, 1fr);
			gap: 0.25rem 1.5rem;
			align-items: start;
			padding: 0.75rem 0;
		}
		.field + .field { border-top: 1px solid color-mix(in oklab, var(--color-base-content) 7%, transparent); }
		.help { font-size: 0.8125rem; line-height: 1.35; }
		.path {
			display: flex;
			align-items: center;
			min-width: 0;
			height: 2rem;
			padding: 0 0.75rem;
			border-radius: var(--radius-field);
			background: var(--color-base-300);
			font-family: var(--font-mono);
			font-size: 0.8125rem;
		}
		.swatch {
			display: flex;
			flex-direction: column;
			gap: 0.25rem;
			padding: 0.25rem;
			border: 1px solid transparent;
			border-radius: var(--radius-box);
			text-align: left;
			transition: background-color 150ms ease-out, border-color 150ms ease-out;
		}
		.swatch:hover:not(:disabled) { background: color-mix(in oklab, var(--color-base-content) 6%, transparent); }
		.swatch.is-active { border-color: var(--color-primary); box-shadow: inset 0 0 0 1px var(--color-primary); }
		.swatch:disabled { opacity: 0.45; cursor: not-allowed; }
		.preview {
			display: flex;
			align-items: center;
			gap: 0.25rem;
			height: 2.25rem;
			padding: 0 0.5rem;
			border-radius: var(--radius-field);
			border: 1px solid color-mix(in oklab, var(--color-base-content) 14%, transparent);
			background: var(--color-base-100);
			color: var(--color-base-content);
			font-size: 0.875rem;
			font-weight: 600;
		}
		.chip { width: 0.75rem; height: 0.75rem; border-radius: 999px; }
		@media (prefers-reduced-motion: reduce) { .swatch { transition: none; } }
	`,
})
export class SettingsComponent implements OnInit {
	settingsService = inject(SettingsService)

	@ViewChild('sections', { static: true }) sectionsEl: ElementRef<HTMLElement>

	readonly themes = themes
	readonly sectionIndex: { id: SectionId; label: string }[] = [
		{ id: 'library', label: 'Library' },
		{ id: 'downloads', label: 'Downloads' },
		{ id: 'setlists', label: 'Setlists' },
		{ id: 'appearance', label: 'Appearance' },
		{ id: 'updates', label: 'Updates' },
		{ id: 'about', label: 'About' },
	]
	readonly concurrencyOptions = [1, 2, 3, 4]
	activeSection = signal<SectionId>('library')
	showFolderNameHelp = signal(false)
	customThemeError = signal('')
	/** Ignore scroll-spy updates while a click on the section index is scrolling the column. */
	private scrollSpyPausedUntil = 0

	chartFolderName: FormControl<string>
	isSng: FormControl<boolean>
	downloadVideos: FormControl<boolean>
	isCompactTable: FormControl<boolean>

	artistColumn: FormControl<boolean>
	albumColumn: FormControl<boolean>
	genreColumn: FormControl<boolean>
	yearColumn: FormControl<boolean>
	charterColumn: FormControl<boolean>
	lengthColumn: FormControl<boolean>
	difficultyColumn: FormControl<boolean>
	uploadedColumn: FormControl<boolean>

	updateAvailable = signal<'yes' | 'no' | 'error'>('no')
	loginClicked = signal(false)
	downloadUpdateText = signal('Download update')
	retryUpdateText = signal('Try again')
	updateDownloading = signal(false)
	updateDownloaded = signal(false)
	updateRetrying = signal(false)
	currentVersion = signal('')
	/** The version offered by the last `updateAvailable` event, e.g. "v1.2.0". */
	latestVersion = signal<string | null>(null)
	/** 0..100 while an update downloads; `null` until the first progress event. */
	updatePercent = signal<number | null>(null)

	/** The version for the marquee figure, without the "v" (the letterboard capitalises everything). */
	versionNumber = computed(() => this.currentVersion().replace(/^v/, ''))

	/** The marquee's bulb row: only while an update is downloading. */
	marqueeProgress = computed<number | null | undefined>(() => {
		if (!this.updateDownloading() || this.updateDownloaded()) {
			return undefined
		}
		const percent = this.updatePercent()
		return percent === null ? null : percent / 100
	})

	updateFigure = computed(() => {
		if (this.updateDownloaded()) {
			return { value: 'Ready', label: 'restart to update' }
		}
		if (this.updateDownloading()) {
			return { value: `${(this.updatePercent() ?? 0).toFixed(0)}%`, label: 'downloading update' }
		}
		switch (this.updateAvailable()) {
			case 'yes': return { value: this.latestVersion()?.replace(/^v/, '') ?? 'New', label: 'update available' }
			case 'error': return { value: 'Check failed', label: 'updates' }
			default: return { value: 'Up to date', label: 'updates' }
		}
	})

	constructor() {
		const ss = this.settingsService

		this.chartFolderName = new FormControl<string>(ss.chartFolderName, { nonNullable: true })
		this.chartFolderName.valueChanges.subscribe(value => ss.chartFolderName = value)

		this.isSng = new FormControl<boolean>(ss.isSng, { nonNullable: true })
		this.isSng.valueChanges.subscribe(value => this.settingsService.isSng = value)
		this.downloadVideos = new FormControl<boolean>(ss.downloadVideos, { nonNullable: true })
		this.downloadVideos.valueChanges.subscribe(value => this.settingsService.downloadVideos = value)
		this.isCompactTable = new FormControl<boolean>(this.settingsService.isCompactTable, { nonNullable: true })
		this.isCompactTable.valueChanges.subscribe(value => ss.isCompactTable = value)

		this.artistColumn = new FormControl<boolean>(ss.visibleColumns.includes('artist'), { nonNullable: true })
		this.albumColumn = new FormControl<boolean>(ss.visibleColumns.includes('album'), { nonNullable: true })
		this.genreColumn = new FormControl<boolean>(ss.visibleColumns.includes('genre'), { nonNullable: true })
		this.yearColumn = new FormControl<boolean>(ss.visibleColumns.includes('year'), { nonNullable: true })
		this.charterColumn = new FormControl<boolean>(ss.visibleColumns.includes('charter'), { nonNullable: true })
		this.lengthColumn = new FormControl<boolean>(ss.visibleColumns.includes('length'), { nonNullable: true })
		this.difficultyColumn = new FormControl<boolean>(ss.visibleColumns.includes('difficulty'), { nonNullable: true })
		this.uploadedColumn = new FormControl<boolean>(ss.visibleColumns.includes('uploaded'), { nonNullable: true })

		this.artistColumn.valueChanges.subscribe(value => value ? ss.addVisibleColumn('artist') : ss.removeVisibleColumn('artist'))
		this.albumColumn.valueChanges.subscribe(value => value ? ss.addVisibleColumn('album') : ss.removeVisibleColumn('album'))
		this.genreColumn.valueChanges.subscribe(value => value ? ss.addVisibleColumn('genre') : ss.removeVisibleColumn('genre'))
		this.yearColumn.valueChanges.subscribe(value => value ? ss.addVisibleColumn('year') : ss.removeVisibleColumn('year'))
		this.charterColumn.valueChanges.subscribe(value => value ? ss.addVisibleColumn('charter') : ss.removeVisibleColumn('charter'))
		this.lengthColumn.valueChanges.subscribe(value => value ? ss.addVisibleColumn('length') : ss.removeVisibleColumn('length'))
		this.difficultyColumn.valueChanges
			.subscribe(value => value ? ss.addVisibleColumn('difficulty') : ss.removeVisibleColumn('difficulty'))
		this.uploadedColumn.valueChanges.subscribe(value => value ? ss.addVisibleColumn('uploaded') : ss.removeVisibleColumn('uploaded'))
	}

	async ngOnInit() {
		window.electron.on.updateAvailable(result => {
			this.updateAvailable.set(result !== null ? 'yes' : 'no')
			this.updateRetrying.set(false)
			this.retryUpdateText.set('Try again')
			if (result !== null) {
				const version = result.version.startsWith('v') ? result.version : `v${result.version}`
				this.latestVersion.set(version)
				this.downloadUpdateText.set(`Download update (${version})`)
			}
		})
		window.electron.on.updateError(err => {
			console.log(err)
			this.updateAvailable.set('error')
			this.updateRetrying.set(false)
			this.retryUpdateText.set('Try again')
		})
		window.electron.invoke.getCurrentVersion().then(version => {
			this.currentVersion.set(`v${version}`)
		})
		window.electron.invoke.getUpdateAvailable().then(isAvailable => {
			this.updateAvailable.set(isAvailable)
		})
	}

	scrollToSection(id: SectionId) {
		const scroller = this.sectionsEl.nativeElement
		const section = scroller.querySelector<HTMLElement>(`#settings-${id}`)
		if (!section) {
			return
		}
		this.activeSection.set(id)
		this.scrollSpyPausedUntil = Date.now() + 700
		const top = scroller.scrollTop + section.getBoundingClientRect().top - scroller.getBoundingClientRect().top
		const reduceMotion = window.matchMedia('(prefers-reduced-motion: reduce)').matches
		scroller.scrollTo({ top, behavior: reduceMotion ? 'auto' : 'smooth' })
	}

	/** Scroll spy: the section index marks the last section whose top has reached the top of the column. */
	onSectionsScroll() {
		if (Date.now() < this.scrollSpyPausedUntil) {
			return
		}
		const scroller = this.sectionsEl.nativeElement
		const scrollerTop = scroller.getBoundingClientRect().top
		let current: SectionId = this.sectionIndex[0].id
		for (const { id } of this.sectionIndex) {
			const section = scroller.querySelector<HTMLElement>(`#settings-${id}`)
			if (section && section.getBoundingClientRect().top - scrollerTop <= 32) {
				current = id
			}
		}
		if (scroller.scrollTop + scroller.clientHeight >= scroller.scrollHeight - 2) {
			current = this.sectionIndex[this.sectionIndex.length - 1].id
		}
		this.activeSection.set(current)
	}

	async addLibraryFolder() {
		const result = await window.electron.invoke.showOpenDialog({
			title: 'Choose library folder',
			defaultPath: this.settingsService.defaultLibraryPath || '',
			properties: ['openDirectory'],
		})

		if (result.canceled === false) {
			const isFirstFolder = this.settingsService.libraryFolders.length === 0
			this.settingsService.addLibraryFolder(result.filePaths[0], isFirstFolder)
		}
	}

	removeLibraryFolder(path: string) {
		this.settingsService.removeLibraryFolder(path)
	}

	setDefaultFolder(path: string) {
		this.settingsService.setDefaultLibraryFolder(path)
	}

	openFolder(path: string) {
		window.electron.emit.showFolder(path)
	}

	async chooseSetlistFolder() {
		const result = await window.electron.invoke.showOpenDialog({
			title: 'Choose setlist folder',
			defaultPath: this.settingsService.setlistFolder || this.settingsService.defaultLibraryPath || '',
			properties: ['openDirectory'],
		})

		if (result.canceled === false) {
			this.settingsService.setlistFolder = result.filePaths[0]
		}
	}

	useDefaultSetlistFolder() {
		this.settingsService.setlistFolder = undefined
	}

	setDownloadConcurrency(value: number) {
		this.settingsService.downloadConcurrency = value
	}

	/** The checked state of a checkbox or toggle from its change event. */
	checked(event: Event) {
		return (event.target as HTMLInputElement).checked
	}

	zoomPercent() {
		return Math.round(this.settingsService.zoomFactor * 100)
	}

	resetZoom() {
		this.settingsService.zoomFactor = 1
	}

	async getCustomTheme() {
		const result = await window.electron.invoke.showOpenDialog({
			title: 'Choose custom theme',
			defaultPath: this.settingsService.customThemePath || '',
			properties: ['openFile'],
			filters: [
				{ name: "Themes", extensions: ["json"] },
			],
		})

		if (result.canceled === false) {
			const path = result.filePaths[0].replace(/\\/g, '/')
			const newThemeColors = await window.electron.invoke.getThemeColors(path)

			if (newThemeColors) {
				this.customThemeError.set('')
				this.settingsService.customTheme = newThemeColors
				this.settingsService.customThemePath = path.substring(0, path.lastIndexOf('/'))
			} else {
				this.customThemeError.set(`${result.filePaths[0]} isn't a valid theme JSON file.`)
			}
		}
	}

	clearCustomTheme() {
		this.settingsService.customTheme = null
	}

	openUrl(url: string) {
		window.electron.emit.openUrl(url)
	}

	setTheme(theme: typeof themes[number]) {
		this.settingsService.theme = theme
	}

	capitalize(text: string) {
		return _.capitalize(text)
	}

	async downloadUpdate() {
		if (this.updateDownloaded()) {
			window.electron.emit.quitAndInstall()
		} else if (!this.updateDownloading()) {
			if (await window.electron.invoke.getPlatform() === 'darwin') { // Thanks Apple...
				this.openUrl('https://github.com/icantcodeatall123/BridgeHero/releases/latest')
			} else {
				this.updateDownloading.set(true)
				this.updatePercent.set(null)
				window.electron.emit.downloadUpdate()
				this.downloadUpdateText.set('Downloading... (0%)')
				window.electron.on.updateProgress(result => {
					this.updatePercent.set(result.percent)
					this.downloadUpdateText.set(`Downloading... (${result.percent.toFixed(0)}%)`)
				})
				window.electron.on.updateDownloaded(() => {
					this.downloadUpdateText.set('Quit and install update')
					this.updateDownloaded.set(true)
				})
			}
		}
	}

	retryUpdate() {
		if (this.updateRetrying() === false) {
			this.updateRetrying.set(true)
			this.retryUpdateText.set('Retrying...')
			window.electron.emit.retryUpdate()
		}
	}

	toggleDevTools() {
		window.electron.emit.toggleDevTools()
	}
}
