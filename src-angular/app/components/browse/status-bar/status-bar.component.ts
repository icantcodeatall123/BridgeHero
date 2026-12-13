import { Component, ElementRef, Injector, ViewChild, afterNextRender, inject, computed, effect } from '@angular/core'
import { DecimalPipe } from '@angular/common'

import _ from 'lodash'

import { removeStyleTags } from '../../../../../src-shared/UtilFunctions.js'
import { DownloadService } from '../../../core/services/download.service'
import { SearchService } from '../../../core/services/search.service'
import { SelectionService } from '../../../core/services/selection.service'
import { DownloadsModalComponent } from './downloads-modal/downloads-modal.component'

/** How the sort line names each sortable column. */
const sortNames: Record<string, string> = {
	name: 'name',
	artist: 'artist',
	album: 'album',
	genre: 'genre',
	year: 'year',
	charter: 'charter',
	length: 'length',
	modifiedTime: 'uploaded',
}

/** The words for ascending and descending order of the columns that aren't sorted alphabetically. */
const sortOrders: Record<string, [string, string]> = {
	year: ['oldest first', 'newest first'],
	length: ['shortest first', 'longest first'],
	modifiedTime: ['oldest first', 'newest first'],
}

/**
 * The prompt bar of Browse: the result count and its sort on the left, the download figures with the star-power
 * tube while a batch runs, and the page's batch prompts on the right (downloads list, download the ticked charts).
 */
@Component({
	selector: 'app-status-bar',
	standalone: true,
	imports: [DecimalPipe, DownloadsModalComponent],
	templateUrl: './status-bar.component.html',
	styles: `
		:host { display: block; flex-shrink: 0; }

		/* Three things are read on the left: the count, the sort it is in, and the hint (or the running batch).
		   A wide gap parts them; a number and its caption stay close. All of it sits on the info group's one baseline. */
		.bar-info { column-gap: 1.25rem; }
		/* The count and its sort are one group so only they are announced (aria-live). The group is a line of text set
		   in the figure's size, so its line box is the tallest thing in the bar whatever it holds (a count, "Searching")
		   and whatever stands beside it (the hint, the tube): the baseline stays where it is from one state to the next. */
		.bar-group {
			font-family: var(--font-menu);
			font-size: 1.375rem;
			line-height: 1.3;
			white-space: nowrap;
		}
		.bar-group > .sort-line { margin-left: 1.25rem; }

		/* A figure on one line: the number in menu capitals with its caption beside it, like the game's "93 SONGS". */
		.bar-figure { display: inline-flex; align-items: baseline; gap: 0.4rem; line-height: 1; white-space: nowrap; }
		.bar-figure .figure-value { font-size: 1.375rem; }
		.bar-figure .figure-label { margin-top: 0; }
		.figure-of {
			margin-inline: 0.3em;
			font-size: 0.75em;
			font-weight: 600;
			text-transform: uppercase;
			letter-spacing: 0.06em;
			color: color-mix(in oklab, var(--color-base-content) 62%, transparent);
		}

		/* The sort is a caption in the same voice as the figure's ("charts"). */
		.sort-line {
			font-size: 0.75rem;
			font-weight: 600;
			line-height: 1;
			letter-spacing: 0.07em;
			white-space: nowrap;
			color: color-mix(in oklab, var(--color-base-content) 62%, transparent);
		}

		/* Marks without a baseline centre on the line of text instead. */
		.bar-divider {
			align-self: center;
			width: 1px;
			height: 1.5rem;
			background: var(--hairline);
			box-shadow: 1px 0 0 var(--trim-lo);
		}
		.bar-progress {
			display: flex;
			flex: 1 1 6rem;
			flex-direction: column;
			align-self: center;
			gap: 0.25rem;
			min-width: 6rem;
			max-width: 28rem;
		}
	`,
})
export class StatusBarComponent {
	downloadService = inject(DownloadService)
	searchService = inject(SearchService)
	private selectionService = inject(SelectionService)

	@ViewChild('downloadsModal', { static: false }) downloadsModalComponent: ElementRef
	private injector = inject(Injector)
	/** The toolbar's last request to open the downloads list that this bar has answered. */
	private panelRequestHandled = this.downloadService.panelRequest()

	selectedGroupIds = computed(() => {
		const selections = this.selectionService.selections()
		return _.keys(_.pickBy(selections)).map(k => Number(k))
	})

	/** How many charts the search found, `undefined` until the first results arrive. */
	found = computed(() => this.searchService.songsResponse().found)

	/** The sort line under the count, e.g. "name, A to Z" (the results come by relevance until a column is sorted). */
	sortText = computed(() => {
		const column = this.searchService.sortColumn()
		if (column === null) { return 'relevance' }
		const [ascending, descending] = sortOrders[column] ?? ['A to Z', 'Z to A']
		return `${sortNames[column]}, ${this.searchService.sortDirection() === 'asc' ? ascending : descending}`
	})

	/** The current batch of downloads (finished downloads from an earlier batch are "stale"). */
	private batch = computed(() => this.downloadService.downloads().filter(d => !d.stale))
	batchCount = computed(() => this.batch().length)
	doneCount = computed(() => this.batch().filter(d => d.type === 'done').length)
	errorCount = computed(() => this.downloadService.downloads().filter(d => d.type === 'error').length)

	/** Overall download progress (0..1), `null` while unknown, `undefined` (no tube) when nothing is downloading. */
	progress = computed(() => {
		if (!this.batch().some(d => d.type === 'good')) { return undefined }
		const percent = this.downloadService.totalDownloadingPercent()
		return percent === null ? null : percent / 100
	})

	progressPercent = computed(() => Math.round(Math.min(1, Math.max(0, this.progress() ?? 0)) * 100))

	progressLabel = computed(() => `Downloads: ${this.doneCount()} of ${this.batchCount()} done`)

	/** Finished downloads can be cleared from the bar once nothing is running. */
	canClearCompleted = computed(() => this.downloadService.completedCount() > 0 && this.progress() === undefined)

	constructor() {
		// The toolbar's downloads chip asks for the downloads list: open it once the bar has rendered.
		effect(() => {
			const request = this.downloadService.panelRequest()
			if (request <= this.panelRequestHandled) return
			this.panelRequestHandled = request
			afterNextRender(() => {
				const dialog = this.downloadsModalComponent?.nativeElement as HTMLDialogElement | undefined
				if (dialog && !dialog.open && this.downloadService.downloadCount() > 0) dialog.showModal()
			}, { injector: this.injector })
		})

		// Watch for download count changes to close modal when empty
		effect(() => {
			const count = this.downloadService.downloadCount()
			if (count === 0 && this.downloadsModalComponent?.nativeElement) {
				this.downloadsModalComponent.nativeElement.close()
			}
		})
	}

	async downloadSelected() {
		const selectedIds = this.selectedGroupIds()
		const selectedCharts = this.searchService.groupedSongs().filter(gs => selectedIds.includes(gs[0].groupId))

		for (const chart of _.uniqBy(selectedCharts, gs => `${removeStyleTags(gs[0].artist ?? 'Unknown Artist')
			} - ${removeStyleTags(gs[0].name ?? 'Unknown Name')
			} (${removeStyleTags(gs[0].charter ?? 'Unknown Charter')})`)) {
			this.downloadService.addDownload(chart[0])
		}
	}

	clearCompleted() {
		this.downloadService.cancelAllCompleted()
	}
}
