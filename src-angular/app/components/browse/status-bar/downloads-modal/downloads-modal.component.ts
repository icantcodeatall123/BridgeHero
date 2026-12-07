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
	styles: `
		.dl-head {
			display: flex;
			flex-shrink: 0;
			align-items: center;
			gap: 1.25rem;
			padding: 0.875rem 0.75rem 0.75rem 1.25rem;
			box-shadow: inset 0 -1px 0 var(--hairline);
		}
		.dl-title {
			font-family: var(--font-menu);
			font-weight: 800;
			font-size: 1.375rem;
			line-height: 1;
			text-transform: uppercase;
			letter-spacing: 0.04em;
		}
		.dl-figure { display: inline-flex; align-items: baseline; gap: 0.35rem; line-height: 1; white-space: nowrap; }
		.dl-figure .figure-value { font-size: 1.125rem; }
		.dl-figure .figure-label { margin-top: 0; font-size: 0.6875rem; }
		.figure-of {
			margin-inline: 0.3em;
			font-size: 0.75em;
			font-weight: 600;
			text-transform: uppercase;
			letter-spacing: 0.06em;
			color: color-mix(in oklab, var(--color-base-content) 62%, transparent);
		}

		.empty-socket { width: 1.5rem; height: 1.5rem; }

		.dl-row {
			display: flex;
			align-items: flex-start;
			gap: 0.75rem;
			padding: 0.75rem 0.5rem 0.75rem 0.75rem;
			border-radius: var(--radius-field);
			transition: background-color 120ms ease-out;
		}
		.dl-row + .dl-row { box-shadow: inset 0 1px 0 var(--hairline); }
		.dl-row:hover { background: color-mix(in oklab, var(--color-base-content) 4%, transparent); }
		.dl-row.is-error { background: color-mix(in oklab, var(--color-error) 7%, transparent); }

		.dl-foot {
			display: flex;
			flex-shrink: 0;
			align-items: center;
			justify-content: space-between;
			gap: 0.75rem;
			min-height: 3.25rem;
			padding: 0.5rem 0.75rem 0.5rem 1.25rem;
			background: color-mix(in oklab, var(--color-base-content) 3%, var(--color-base-200));
			box-shadow: inset 0 1px 0 var(--hairline);
		}
	`,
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

	/** A download's progress as a whole percent for the tube (0 while unknown). */
	roundPercent(percent: number | null) {
		return Math.round(Math.min(100, Math.max(0, percent ?? 0)))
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
