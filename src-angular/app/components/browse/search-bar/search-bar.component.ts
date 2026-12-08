import { AfterViewInit, Component, ElementRef, OnInit, ViewChild, inject, signal, computed, effect } from '@angular/core'
import { AbstractControl, FormBuilder, FormControl, ReactiveFormsModule, FormsModule } from '@angular/forms'

import dayjs from 'dayjs'
import { distinctUntilChanged, switchMap, throttleTime } from 'rxjs'
import { Difficulty, Instrument } from 'scan-chart'
import { SearchService } from 'src-angular/app/core/services/search.service'
import { difficulties, difficultyDisplay, drumsReviewedDisplay, drumTypeDisplay, DrumTypeName, drumTypeNames, instrumentDisplay, instruments } from 'src-shared/UtilFunctions'

@Component({
	selector: 'app-search-bar',
	standalone: true,
	imports: [ReactiveFormsModule, FormsModule],
	templateUrl: './search-bar.component.html',
	host: { class: 'block relative z-20' },
	styles: `
		/* Browse has no stage header, so the search well is the headline: tall, with big type and a lit glass. */
		.search-well {
			height: 3.25rem;
			padding-inline: 1rem 0.75rem;
			gap: 0.75rem;
			font-size: 1.125rem;
			background-image: linear-gradient(to bottom, rgb(0 0 0 / 0.18), transparent 60%);
			box-shadow: inset 0 2px 5px rgb(0 0 0 / 0.4), 0 1px 0 var(--trim-hi);
		}
		.search-well:focus-within {
			box-shadow: inset 0 2px 5px rgb(0 0 0 / 0.4), 0 0 0 3px color-mix(in oklab, var(--color-primary) 22%, transparent);
		}
		.search-well input::placeholder { color: color-mix(in oklab, var(--color-base-content) 46%, transparent); }
		/* Narrow windows (down to the 940px minimum): smaller type and a tighter well so the placeholder fits whole. */
		@media (max-width: 1100px) {
			.search-well { font-size: 1rem; padding-inline: 0.75rem 0.5rem; gap: 0.5rem; }
		}
		.search-icon {
			font-size: 1.125rem;
			color: color-mix(in oklab, var(--color-base-content) 55%, transparent);
			transition: color 150ms ease-out;
		}
		.search-well:focus-within .search-icon { color: var(--color-primary); }

		.filter-select { height: 3.25rem; font-size: 0.9375rem; }
		label.filter-select { gap: 0.6rem; }

		.advanced-toggle { height: 3.25rem; padding-inline: 1rem; }
		/* Open: lit like a chosen menu item. */
		.advanced-toggle.is-open {
			--btn-bg: color-mix(in oklab, var(--color-primary) 18%, var(--color-base-100));
			--btn-border: color-mix(in oklab, var(--color-primary) 55%, transparent);
			background-image: linear-gradient(to bottom, color-mix(in oklab, var(--color-primary) 16%, transparent), transparent);
			box-shadow: inset 0 0 0 1px color-mix(in oklab, var(--color-primary) 45%, transparent), inset 0 1px 0 var(--trim-hi);
		}

		.advanced-sheet { padding: 1.25rem 1.25rem 1rem; }
		.col-head { font-size: 0.75rem; justify-self: center; align-self: baseline; }
		.field-label { font-size: 0.875rem; color: color-mix(in oklab, var(--color-base-content) 82%, transparent); }
		.field-label.has-tip {
			text-decoration: underline dotted;
			text-decoration-color: color-mix(in oklab, var(--color-base-content) 40%, transparent);
			text-underline-offset: 4px;
		}
		.sheet-foot {
			display: flex;
			align-items: flex-end;
			gap: 1rem;
			margin-top: 1.25rem;
			padding-top: 0.875rem;
			box-shadow: inset 0 1px 0 var(--hairline);
		}
	`,
})
export class SearchBarComponent implements OnInit, AfterViewInit {
	private searchService = inject(SearchService)
	private fb = inject(FormBuilder)

	@ViewChild('searchInput') searchInput: ElementRef<HTMLInputElement>

	@ViewChild('hasSoloSections') hasSoloSections: ElementRef<HTMLInputElement>
	@ViewChild('hasForcedNotes') hasForcedNotes: ElementRef<HTMLInputElement>
	@ViewChild('hasOpenNotes') hasOpenNotes: ElementRef<HTMLInputElement>
	@ViewChild('hasTapNotes') hasTapNotes: ElementRef<HTMLInputElement>
	@ViewChild('hasRollLanes') hasRollLanes: ElementRef<HTMLInputElement>
	@ViewChild('has2xKick') has2xKick: ElementRef<HTMLInputElement>

	showAdvanced = signal(false)
	instruments = instruments
	difficulties = difficulties
	drumTypes = drumTypeNames
	instrumentDisplay = instrumentDisplay
	difficultyDisplay = difficultyDisplay
	drumTypeDisplay = drumTypeDisplay
	drumsReviewedDisplay = drumsReviewedDisplay

	advancedSearchForm: ReturnType<this['getAdvancedSearchForm']>
	startValidation = signal(false)

	// Reactive getters
	searchLoading = computed(() => this.searchService.searchLoading())
	advancedSearchErrors = computed(() => this.searchService.advancedSearchErrors())
	rejectedFields = computed(() => new Set(this.advancedSearchErrors().map(error => error.path[0])))
	instrument = computed(() => this.searchService.instrument())
	difficulty = computed(() => this.searchService.difficulty())
	drumType = computed(() => this.searchService.drumType())
	drumsReviewed = computed(() => this.searchService.drumsReviewed())

	// Search control with signal
	searchValue = signal('')

	/** The text fields of the advanced search (each has a value, "exact" and "exclude"). */
	readonly textFields = [
		{ key: 'name', label: 'Name' },
		{ key: 'artist', label: 'Artist' },
		{ key: 'album', label: 'Album' },
		{ key: 'genre', label: 'Genre' },
		{ key: 'year', label: 'Year' },
		{ key: 'charter', label: 'Charter' },
	] as const

	/** The min/max ranges of the advanced search. */
	readonly ranges = [
		{ label: 'Length (minutes)', min: 'minLength', max: 'maxLength', tip: null },
		{ label: 'Intensity', min: 'minIntensity', max: 'maxIntensity', tip: 'Also known as chart difficulty. Usually a number from 0 to 6.' },
		{ label: 'Average NPS', min: 'minAverageNPS', max: 'maxAverageNPS', tip: 'Average notes per second.' },
		{ label: 'Max NPS', min: 'minMaxNPS', max: 'maxMaxNPS', tip: 'Notes per second in the densest part of the chart.' },
		{ label: 'Year', min: 'minYear', max: 'maxYear', tip: null },
	] as const

	constructor() {
		// Switches that don't apply to the chosen instrument are disabled; runs again whenever the instrument changes.
		// (Created here because effect() needs an injection context, which lifecycle hooks don't have.)
		effect(() => {
			this.instrument()
			this.updateDisabledControls()
		})
	}

	ngOnInit() {
		this.initializeAdvancedSearchForm()
	}

	ngAfterViewInit() {
		this.searchInput.nativeElement.focus()
		this.updateDisabledControls()
	}

	onSearchInput(value: string) {
		this.searchValue.set(value)
		// Debounce and search
		this.searchService.searchValue.set(value)
		this.searchService.search(value || '*').subscribe()
	}

	clearSearch() {
		this.onSearchInput('')
		this.searchInput.nativeElement.focus()
	}

	/** Sentence case for option labels ("Any Instrument" becomes "Any instrument"); acronyms such as "GHL" stay as they are. */
	sentenceCase(label: string) {
		return label
			.split(' ')
			.map((word, index) => (index === 0 || word === word.toUpperCase() ? word : word.toLowerCase()))
			.join(' ')
	}

	setShowAdvanced(showAdvanced: boolean) {
		this.showAdvanced.set(showAdvanced)
		if (showAdvanced) {
			this.startValidation.set(false)
		}
	}

	/** `value` is the chosen option's value; an empty string means "any". */
	setInstrument(value: string) {
		this.searchService.setInstrument(value ? value as Instrument : null)
	}

	setDifficulty(value: string) {
		this.searchService.setDifficulty(value ? value as Difficulty : null)
	}

	setDrumType(value: string) {
		this.searchService.setDrumType(value ? value as DrumTypeName : null)
	}

	setDrumsReviewed(drumsReviewed: boolean) {
		this.searchService.setDrumsReviewed(drumsReviewed)
	}

	get todayDate() {
		return dayjs().format('YYYY-MM-DD')
	}

	initializeAdvancedSearchForm() {
		this.advancedSearchForm = this.getAdvancedSearchForm() as ReturnType<this['getAdvancedSearchForm']>

		for (const key of ['name', 'artist', 'album', 'genre', 'year', 'charter'] as const) {
			this.advancedSearchForm.get(key)?.get('exact')?.disable()
			this.advancedSearchForm.get(key)?.get('exclude')?.disable()
			this.advancedSearchForm.get(key)?.get('value')?.valueChanges.subscribe(value => {
				if (value) {
					this.advancedSearchForm.get(key)?.get('exact')?.enable()
					this.advancedSearchForm.get(key)?.get('exclude')?.enable()
				} else {
					this.advancedSearchForm.get(key)?.get('exact')?.disable()
					this.advancedSearchForm.get(key)?.get('exact')?.setValue(false)
					this.advancedSearchForm.get(key)?.get('exclude')?.disable()
					this.advancedSearchForm.get(key)?.get('exclude')?.setValue(false)
				}
			})
		}
	}

	updateDisabledControls() {
		if (!this.hasForcedNotes?.nativeElement) return

		const isDrums = this.searchService.instrument() === 'drums'
		const isAny = this.searchService.instrument() === null
		const explanation = 'Not available for the current instrument.'

		this.hasForcedNotes.nativeElement.disabled = isDrums && !isAny
		this.hasOpenNotes.nativeElement.disabled = isDrums && !isAny
		this.hasTapNotes.nativeElement.disabled = isDrums && !isAny
		this.hasRollLanes.nativeElement.disabled = !isDrums && !isAny
		this.has2xKick.nativeElement.disabled = !isDrums && !isAny

		this.hasForcedNotes.nativeElement.title = isDrums && !isAny ? explanation : ''
		this.hasOpenNotes.nativeElement.title = isDrums && !isAny ? explanation : ''
		this.hasTapNotes.nativeElement.title = isDrums && !isAny ? explanation : ''
		this.hasRollLanes.nativeElement.title = !isDrums && !isAny ? explanation : ''
		this.has2xKick.nativeElement.title = !isDrums && !isAny ? explanation : ''

		if (!isAny) {
			if (isDrums) {
				this.advancedSearchForm.get('hasForcedNotes')?.setValue(null)
				this.advancedSearchForm.get('hasOpenNotes')?.setValue(null)
				this.advancedSearchForm.get('hasTapNotes')?.setValue(null)
				this.hasForcedNotes.nativeElement.indeterminate = true
				this.hasOpenNotes.nativeElement.indeterminate = true
				this.hasTapNotes.nativeElement.indeterminate = true
			} else {
				this.advancedSearchForm.get('hasRollLanes')?.setValue(null)
				this.advancedSearchForm.get('has2xKick')?.setValue(null)
				this.hasRollLanes.nativeElement.indeterminate = true
				this.has2xKick.nativeElement.indeterminate = true
			}
		}
	}

	getAdvancedSearchForm() {
		return this.fb.group({
			name: this.fb.nonNullable.group({ value: '', exact: false, exclude: false }),
			artist: this.fb.nonNullable.group({ value: '', exact: false, exclude: false }),
			album: this.fb.nonNullable.group({ value: '', exact: false, exclude: false }),
			genre: this.fb.nonNullable.group({ value: '', exact: false, exclude: false }),
			year: this.fb.nonNullable.group({ value: '', exact: false, exclude: false }),
			charter: this.fb.nonNullable.group({ value: '', exact: false, exclude: false }),
			minLength: null as number | null,
			maxLength: null as number | null,
			minIntensity: null as number | null,
			maxIntensity: null as number | null,
			minAverageNPS: null as number | null,
			maxAverageNPS: null as number | null,
			minMaxNPS: null as number | null,
			maxMaxNPS: null as number | null,
			minYear: null as number | null,
			maxYear: null as number | null,
			modifiedAfter: this.fb.nonNullable.control('', { validators: dateValidator }),
			hash: this.fb.nonNullable.control(''),
			trackHash: this.fb.nonNullable.control(''),
			hasSoloSections: null as boolean | null,
			hasForcedNotes: null as boolean | null,
			hasOpenNotes: null as boolean | null,
			hasTapNotes: null as boolean | null,
			hasLyrics: null as boolean | null,
			hasVocals: null as boolean | null,
			hasRollLanes: null as boolean | null,
			has2xKick: null as boolean | null,
			hasIssues: null as boolean | null,
			hasVideoBackground: null as boolean | null,
			modchart: null as boolean | null,
		})
	}

	clickCheckbox(key: string, event: MouseEvent) {
		if (event.target instanceof HTMLInputElement) {
			const control = this.advancedSearchForm.get(key) as FormControl<boolean | null>
			if (control.value === true) {
				control.setValue(false)
				event.target.checked = false
			} else if (control.value === false) {
				control.setValue(null)
				event.target.checked = false
				event.target.indeterminate = true
			} else if (control.value === null) {
				control.setValue(true)
				event.target.checked = true
				event.target.indeterminate = false
			}
		}
	}

	formValue(key: string) {
		return this.advancedSearchForm.get(key)?.value
	}

	searchAdvanced() {
		this.startValidation.set(true)
		if (this.advancedSearchForm.valid && !this.searchService.searchLoading()) {
			this.searchService.advancedSearch({
				instrument: this.instrument(),
				difficulty: this.difficulty(),
				drumType: this.drumType(),
				drumsReviewed: this.drumsReviewed(),
				sort: this.searchService.sortColumn() !== null ? { type: this.searchService.sortColumn()!, direction: this.searchService.sortDirection() } : null,
				source: 'bridge' as const,
				...this.advancedSearchForm.getRawValue(),
			}).subscribe()
		}
	}
}

function dateValidator(control: AbstractControl) {
	if (control.value && isNaN(Date.parse(control.value))) {
		return { 'dateValidator': true }
	}
	return null
}
