import { Component, ElementRef, OnInit, ViewChild, computed, inject, signal } from '@angular/core'
import { ReactiveFormsModule, FormsModule, FormControl } from '@angular/forms'

import _ from 'lodash'
import { SettingsService } from 'src-angular/app/core/services/settings.service'
import { themes } from 'src-shared/Settings'

import { PageHeaderComponent } from '../shared/page-header/page-header.component'

type SectionId = 'library' | 'downloads' | 'setlists' | 'appearance' | 'updates' | 'about'
type ThemeName = typeof themes[number]

/** The two house themes lead the theme picker, each with a one-word note. */
const houseThemeNotes: Partial<Record<ThemeName, string>> = { headliner: 'Default', soundcheck: 'Daylight' }

@Component({
	selector: 'app-settings',
	standalone: true,
	imports: [ReactiveFormsModule, FormsModule, PageHeaderComponent],
	templateUrl: './settings.component.html',
	host: { class: 'flex flex-col flex-1 min-h-0' },
	styles: `
		:host {
			/* One control line: buttons, segments, the input, path wells and option chips are all this tall, and a
			   row's label centres on it. */
			--control-h: 2rem;
			/* The heading strip of a section plate; the section index centres its entries on the first one. */
			--head-h: 3rem;
			/* A library folder row and the padding of the well around the rows. */
			--folder-row-h: 2.25rem;
			--folder-pad: 0.25rem;
		}

		/* ── Section index: a game menu; the current entry is a lit band that points into the page ── */
		.settings-nav {
			--nav-item-h: 2.375rem;
			display: flex;
			flex-direction: column;
			gap: 0.125rem;
			width: 11rem;
			flex-shrink: 0;
			/* the first entry sits on the centre line of the first plate's heading strip (1px is the plate's border) */
			padding: calc(1px + (var(--head-h) - var(--nav-item-h)) / 2) 0 0.75rem;
		}
		.nav-item {
			position: relative;
			display: flex;
			align-items: center;
			gap: 0.5rem;
			height: var(--nav-item-h);
			padding: 0 0.75rem;
			border-radius: var(--radius-field);
			font-family: var(--font-menu);
			font-weight: 700;
			font-size: 1rem;
			text-transform: uppercase;
			letter-spacing: 0.06em;
			text-align: left;
			color: color-mix(in oklab, var(--color-base-content) 60%, transparent);
			transition: color 150ms ease-out, background-color 150ms ease-out;
		}
		.nav-item:hover { color: var(--color-base-content); background: color-mix(in oklab, var(--color-base-content) 5%, transparent); }
		.nav-item.is-current {
			color: var(--color-base-content);
			border-radius: var(--radius-field) 0 0 var(--radius-field);
			background: linear-gradient(90deg, color-mix(in oklab, var(--color-primary) 36%, transparent), color-mix(in oklab, var(--color-primary) 16%, transparent));
			text-shadow: 0 1px 0 rgb(0 0 0 / 0.3);
		}
		.nav-item.is-current::after {
			content: '';
			position: absolute;
			top: 0;
			right: -0.625rem;
			width: 0.625rem;
			height: 100%;
			background: color-mix(in oklab, var(--color-primary) 16%, transparent);
			clip-path: polygon(0 0, 100% 50%, 0 100%);
		}
		.nav-note { margin-top: auto; padding: 0 0.75rem; font-size: 0.75rem; line-height: 1.35; }

		/* ── Section plates: a heading strip, then label and control rows ── */
		.section-head {
			display: flex;
			align-items: center;
			gap: 0.75rem;
			height: var(--head-h);
			padding: 0 1.25rem;
		}
		.section-head .section-title { font-size: 1rem; color: var(--color-base-content); }
		/* Every row is ruled off from what is above it (the heading strip or the row before), so all rows are alike. */
		.field {
			/* the height of the first line of the row's control: one control line, unless the control is a list */
			--lead: var(--control-h);
			display: grid;
			grid-template-columns: minmax(0, 15rem) minmax(0, 1fr);
			gap: 0.5rem 2rem;
			align-items: start;
			padding: 0.95rem 1.25rem;
			border-top: 1px solid var(--hairline);
		}
		/* the folder list's first line is its first row, inside the well's padding and border */
		.field:has(.folder-list, .empty-slot) { --lead: calc(var(--folder-row-h) + 2 * (var(--folder-pad) + 1px)); }
		/* The label's first line shares a centre line with the first line of the control beside it. A <label> is
		   inline by default and would sit lower than a <div> name; both are blocks here. */
		.field-name {
			display: block;
			padding-top: calc((var(--lead) - 1lh) / 2);
			font-size: 0.9375rem;
			font-weight: 600;
			line-height: 1.3;
		}
		.field-help { margin-top: 0.2rem; font-size: 0.8125rem; line-height: 1.4; }
		.field-control { display: flex; flex-direction: column; gap: 0.5rem; min-width: 0; }
		/* single controls (toggles, segments, buttons) sit level with the label's first line */
		.control-line { display: flex; align-items: center; gap: 0.75rem; min-height: var(--control-h); min-width: 0; }
		/* a control that is only text: its first line takes the same centre line */
		.control-text { padding-top: calc((var(--lead) - 1lh) / 2); }
		/* a gem that leads a block of text sits on the centre of the text's first line */
		.gem-lead { margin-top: calc((1lh - var(--gem-size)) / 2); }
		.sub-label {
			font-family: var(--font-menu);
			font-weight: 700;
			font-size: 0.75rem;
			text-transform: uppercase;
			letter-spacing: 0.07em;
			color: color-mix(in oklab, var(--color-base-content) 58%, transparent);
		}

		/* Wells: paths and lists are set into the plate. Drawn from the theme's own deepest surface rather than the
		   shared --well (a black mix), so the larger lists stay clean on light themes too. */
		.well {
			background: color-mix(in oklab, var(--color-base-300) 78%, var(--color-base-100));
			border: 1px solid var(--hairline);
			border-radius: var(--radius-field);
			box-shadow: inset 0 1px 3px rgb(0 0 0 / 0.22);
		}
		.path {
			display: flex;
			align-items: center;
			min-width: 0;
			height: var(--control-h);
			padding: 0 0.75rem;
			font-family: var(--font-mono);
			font-size: 0.8125rem;
		}

		/* Library folders: a short song list; the default folder is the highlighted row. */
		.folder-list { display: flex; flex-direction: column; gap: 2px; padding: var(--folder-pad); }
		.folder-row {
			display: flex;
			align-items: center;
			gap: 0.5rem;
			height: var(--folder-row-h);
			padding: 0 0.25rem;
			border-radius: calc(var(--radius-field) - 2px);
			transition: background-color 120ms ease-out;
		}
		.folder-row:hover { background: color-mix(in oklab, var(--color-base-content) 5%, transparent); }
		.folder-row.is-default {
			background: linear-gradient(90deg, color-mix(in oklab, var(--color-primary) 24%, transparent), color-mix(in oklab, var(--color-primary) 8%, transparent) 60%, color-mix(in oklab, var(--color-primary) 3%, transparent));
		}
		.default-tag {
			flex-shrink: 0;
			padding: 0.125rem 0.4rem;
			border-radius: 0.25rem;
			border: 1px solid color-mix(in oklab, var(--color-primary) 55%, transparent);
			color: var(--color-primary);
			font-family: var(--font-menu);
			font-weight: 700;
			font-size: 0.6875rem;
			line-height: 1.1;
			text-transform: uppercase;
			letter-spacing: 0.08em;
		}
		/* its first line stands where the first folder row would */
		.empty-slot {
			display: flex;
			align-items: flex-start;
			gap: 0.625rem;
			padding: calc(var(--folder-pad) + (var(--folder-row-h) - 1lh) / 2) 0.75rem 0.75rem;
		}

		/* Chart folder name help */
		.tag-chip {
			padding: 0.0625rem 0.375rem;
			border-radius: 0.25rem;
			background: color-mix(in oklab, var(--color-base-content) 8%, transparent);
			font-family: var(--font-mono);
			font-size: 0.75rem;
		}
		.examples td { padding-block: 0.35rem; border-top: 1px solid var(--hairline); vertical-align: top; }
		.examples td:first-child { padding-right: 1rem; white-space: nowrap; }
		.examples tr:first-child td { border-top: 0; }

		/* Segmented choices built on real radios, so the arrow keys still move the choice. */
		.seg { cursor: pointer; }
		.seg:has(input:focus-visible) { outline: 2px solid var(--color-primary); outline-offset: 2px; z-index: 2; }

		/* Column options: lit when on. */
		.opt-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(8rem, 1fr)); gap: 0.375rem; }
		.opt {
			display: flex;
			align-items: center;
			gap: 0.5rem;
			height: var(--control-h);
			padding: 0 0.625rem;
			border-radius: var(--radius-field);
			border: 1px solid var(--hairline);
			font-size: 0.875rem;
			cursor: pointer;
			transition: background-color 150ms ease-out, border-color 150ms ease-out;
		}
		.opt:hover { background: color-mix(in oklab, var(--color-base-content) 5%, transparent); }
		.opt:has(input:checked) {
			background: color-mix(in oklab, var(--color-primary) 11%, transparent);
			border-color: color-mix(in oklab, var(--color-primary) 45%, transparent);
		}

		/* ── Theme picker: each tile is a small stage drawn in its own theme ── */
		.theme-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(6.5rem, 1fr)); gap: 0.875rem; }
		.theme-grid.is-house { grid-template-columns: repeat(auto-fill, minmax(10.5rem, 1fr)); }
		.theme-tile {
			display: flex;
			flex-direction: column;
			gap: 0.5rem;
			min-width: 0;
			text-align: left;
			border-radius: var(--radius-box);
			cursor: pointer;
		}
		.theme-tile:disabled { opacity: 0.45; cursor: not-allowed; }
		/* outside the selection ring */
		.theme-tile:focus-visible { outline-offset: 6px; }
		/* The frame draws the selection ring as an outline, so it takes no room: the stage fills the tile and its
		   edges are the column's edges. */
		.theme-frame {
			/* Resolved here, in the app's theme. The stage below carries its own data-theme, whose corner radius
			   (4px to 2rem across the built-in themes) would otherwise give every tile a different outline. */
			--tile-radius: var(--radius-field);
			display: block;
			border-radius: var(--tile-radius);
			outline: 2px solid transparent;
			outline-offset: 2px;
			transition: outline-color 150ms ease-out, transform 150ms var(--ease-out-expo);
		}
		.theme-tile.is-active .theme-frame, .theme-frame.is-on { outline-color: var(--color-primary); }
		.theme-preview {
			display: flex;
			flex-direction: column;
			justify-content: space-between;
			height: 3.25rem;
			padding: 0.45rem 0.55rem 0.55rem;
			border-radius: var(--tile-radius);
			background:
				radial-gradient(130% 100% at 50% -45%, color-mix(in oklab, var(--color-primary) 30%, transparent), transparent 70%),
				var(--color-base-100);
			color: var(--color-base-content);
			box-shadow: inset 0 0 0 1px color-mix(in oklab, var(--color-base-content) 14%, transparent), 0 6px 14px -10px rgb(0 0 0 / 0.75);
		}
		.theme-grid.is-house .theme-preview { height: 4.25rem; padding: 0.55rem 0.7rem 0.7rem; }
		/* the stage lifts with its selection ring */
		.theme-tile:hover:not(:disabled) .theme-frame { transform: translateY(-2px); }
		.tp-top { display: flex; align-items: center; justify-content: space-between; gap: 0.375rem; }
		.tp-text { font-family: var(--font-menu); font-weight: 800; font-size: 1rem; line-height: 1; letter-spacing: 0.02em; }
		.theme-grid.is-house .tp-text { font-size: 1.375rem; }
		.tp-primary {
			width: 1.75rem;
			height: 0.75rem;
			border-radius: 0.25rem;
			background: linear-gradient(to bottom, color-mix(in oklab, white 25%, transparent), transparent 60%), var(--color-primary);
		}
		.theme-grid.is-house .tp-primary { width: 2.75rem; height: 1rem; }
		.tp-tube {
			position: relative;
			height: 0.3125rem;
			border-radius: 999px;
			overflow: hidden;
			background: color-mix(in oklab, var(--color-base-content) 12%, var(--color-base-300));
		}
		.tp-fill { position: absolute; inset: 0 38% 0 0; border-radius: 999px; background: var(--color-accent); }
		/* the name and its smaller note share one baseline; the gem centres on the line */
		.theme-name {
			display: flex;
			align-items: baseline;
			gap: 0.375rem;
			min-width: 0;
			font-size: 0.8125rem;
			color: color-mix(in oklab, var(--color-base-content) 70%, transparent);
		}
		.theme-tile.is-active .theme-name { color: var(--color-base-content); font-weight: 600; }
		/* a smaller mark for the small name; 0.5rem is a whole number of device pixels at every common display scaling */
		.theme-name .gem { --gem-size: 0.5rem; align-self: center; }

		/* Links out of the app read as links: always underlined, quietly. */
		.ext-link {
			text-decoration: underline;
			text-decoration-color: color-mix(in oklab, var(--color-base-content) 35%, transparent);
			text-underline-offset: 0.2em;
			transition: text-decoration-color 150ms ease-out;
		}
		.ext-link:hover { text-decoration-color: currentColor; }

		/* The update figure in the header jumps to the Updates section. */
		.figure-link { cursor: pointer; border-radius: var(--radius-field); }
		.figure-link:hover .figure-label { color: var(--color-base-content); }

		@media (prefers-reduced-motion: reduce) {
			.nav-item, .folder-row, .opt, .theme-frame, .ext-link { transition: none; }
			.theme-tile:hover:not(:disabled) .theme-frame { transform: none; }
		}
	`,
})
export class SettingsComponent implements OnInit {
	settingsService = inject(SettingsService)

	@ViewChild('sections', { static: true }) sectionsEl: ElementRef<HTMLElement>

	readonly themes = themes
	/** Headliner and Soundcheck first, then the rest of the built-in themes. */
	readonly houseThemes = themes.filter(theme => houseThemeNotes[theme] !== undefined)
	readonly otherThemes = themes.filter(theme => houseThemeNotes[theme] === undefined)
	readonly houseThemeNotes = houseThemeNotes
	readonly folderNameTags = ['{name}', '{artist}', '{album}', '{album_track}', '{genre}', '{year}', '{charter}']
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

	/** yes = found and downloading in the background, ready = downloaded and installs when the app restarts. */
	updateAvailable = signal<'yes' | 'no' | 'error' | 'ready'>('no')
	loginClicked = signal(false)
	retryUpdateText = signal('Try again')
	updateRetrying = signal(false)
	updateRestarting = signal(false)
	currentVersion = signal('')
	/** The version offered by the last `updateAvailable` event, e.g. "v1.2.0". */
	latestVersion = signal<string | null>(null)
	/** 0..100 while an update downloads; `null` until the first progress event. */
	updatePercent = signal<number | null>(null)

	/** The version for the header figure, without the "v". */
	versionNumber = computed(() => this.currentVersion().replace(/^v/, ''))

	/** The header's star-power tube: only while an update is downloading (sweeps until the first progress event). */
	headerProgress = computed<number | null | undefined>(() => {
		if (this.updateAvailable() !== 'yes') {
			return undefined
		}
		const percent = this.updatePercent()
		return percent === null ? null : percent / 100
	})

	updateFigure = computed(() => {
		switch (this.updateAvailable()) {
			case 'ready': return { value: 'Ready', label: 'restart to update' }
			case 'yes': {
				const percent = this.updatePercent()
				return percent === null
					? { value: 'Starting', label: 'update download' }
					: { value: `${percent.toFixed(0)}%`, label: 'downloading update' }
			}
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
				this.latestVersion.set(result.version.startsWith('v') ? result.version : `v${result.version}`)
				this.updatePercent.set(null)
			}
		})
		// Updates download by themselves; these keep the section in step with the background download.
		window.electron.on.updateProgress(result => this.updatePercent.set(result.percent))
		window.electron.on.updateDownloaded(() => this.updateAvailable.set('ready'))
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
		window.electron.invoke.getUpdateVersion().then(version => {
			if (version) this.latestVersion.set(`v${version}`)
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

	setTheme(theme: ThemeName) {
		this.settingsService.theme = theme
	}

	capitalize(text: string) {
		return _.capitalize(text)
	}

	/** Installs the downloaded update now and reopens the app (it would otherwise install at the next restart). */
	restartToUpdate() {
		if (this.updateRestarting()) return
		this.updateRestarting.set(true)
		window.electron.emit.quitAndInstall()
	}

	retryUpdate() {
		if (this.updateRetrying() === false) {
			this.updateRetrying.set(true)
			this.retryUpdateText.set('Retrying…')
			window.electron.emit.retryUpdate()
		}
	}

	toggleDevTools() {
		window.electron.emit.toggleDevTools()
	}
}
