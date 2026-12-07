import { Component, ElementRef, ViewChild, inject, computed, effect } from '@angular/core'
import { DecimalPipe } from '@angular/common'

import _ from 'lodash'

import { removeStyleTags } from '../../../../../src-shared/UtilFunctions.js'
import { DownloadService } from '../../../core/services/download.service'
import { SearchService } from '../../../core/services/search.service'
import { SelectionService } from '../../../core/services/selection.service'
import { MarqueeComponent } from '../../shared/marquee/marquee.component'
import { DownloadsModalComponent } from './downloads-modal/downloads-modal.component'

/**
 * The bottom strip of Browse: the marquee with the result count, the download figures and the overall download progress.
 */
@Component({
	selector: 'app-status-bar',
	standalone: true,
	imports: [DecimalPipe, MarqueeComponent, DownloadsModalComponent],
	templateUrl: './status-bar.component.html',
	styles: `
		:host { display: block; flex-shrink: 0; }
	`,
})
export class StatusBarComponent {
	downloadService = inject(DownloadService)
	searchService = inject(SearchService)
	private selectionService = inject(SelectionService)

	@ViewChild('downloadsModal', { static: false }) downloadsModalComponent: ElementRef

	selectedGroupIds = computed(() => {
		const selections = this.selectionService.selections()
		return _.keys(_.pickBy(selections)).map(k => Number(k))
	})

	/** The result count in words, e.g. "97,230 charts" (the marquee shows it in capitals). */
	title = computed(() => {
		const found = this.searchService.songsResponse().found
		if (found === undefined) { return 'Searching' }
		if (found === 0) { return 'No results' }
		return `${found.toLocaleString()} ${found === 1 ? 'chart' : 'charts'}`
	})

	/** The current batch of downloads (finished downloads from an earlier batch are "stale"). */
	private batch = computed(() => this.downloadService.downloads().filter(d => !d.stale))
	batchCount = computed(() => this.batch().length)
	doneCount = computed(() => this.batch().filter(d => d.type === 'done').length)
	errorCount = computed(() => this.downloadService.downloads().filter(d => d.type === 'error').length)

	/** Overall download progress (0..1), `null` while unknown, `undefined` (no bulb row) when nothing is downloading. */
	progress = computed(() => {
		if (!this.batch().some(d => d.type === 'good')) { return undefined }
		const percent = this.downloadService.totalDownloadingPercent()
		return percent === null ? null : percent / 100
	})

	progressLabel = computed(() => `Downloads: ${this.doneCount()} of ${this.batchCount()} done`)

	constructor() {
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
