import { Component, HostBinding, computed, inject } from '@angular/core'

import { SettingsService } from 'src-angular/app/core/services/settings.service'
import { DownloadProgress } from 'src-shared/interfaces/download.interface'
import { resolveChartFolderName } from 'src-shared/UtilFunctions'

import { DownloadService } from '../../../../core/services/download.service'

@Component({
	selector: 'app-downloads-modal',
	standalone: true,
	imports: [],
	templateUrl: './downloads-modal.component.html',
})
export class DownloadsModalComponent {
	@HostBinding('class.contents') contents = true

	downloadService = inject(DownloadService)
	settingsService = inject(SettingsService)

	doneCount = computed(() => this.downloadService.completedCount())
	errorCount = computed(() => this.downloadService.downloads().filter(d => d.type === 'error').length)

	showFile(filepath: string) {
		window.electron.emit.showFile(filepath)
	}

	getDownloadName(download: DownloadProgress) {
		return resolveChartFolderName(this.settingsService.chartFolderName, download.chart)
	}

	statusLabel(download: DownloadProgress) {
		switch (download.type) {
			case 'done': return 'Downloaded'
			case 'error': return 'Failed'
			default: return 'In progress'
		}
	}

	/** What the row's close button does: clear a finished download, dismiss a failed one, or cancel one in progress. */
	removeLabel(download: DownloadProgress) {
		switch (download.type) {
			case 'done': return 'Remove from list'
			case 'error': return 'Dismiss'
			default: return 'Cancel download'
		}
	}
}
