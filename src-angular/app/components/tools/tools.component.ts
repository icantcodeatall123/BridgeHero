import { DecimalPipe } from '@angular/common'
import { Component, computed, inject, signal } from '@angular/core'

import { SettingsService } from 'src-angular/app/core/services/settings.service'
import { ToolInfo, ToolsStatus } from 'src-shared/interfaces/setlists.interface'

import { PageHeaderComponent } from '../shared/page-header/page-header.component'

type ToolId = 'yt-dlp' | 'ffmpeg'

interface ToolRow {
	id: ToolId
	key: keyof ToolsStatus
	purpose: string
	manualInstall: string
}

@Component({
	selector: 'app-tools',
	standalone: true,
	imports: [PageHeaderComponent, DecimalPipe],
	templateUrl: './tools.component.html',
	host: { class: 'flex flex-col flex-1 min-h-0' },
	styles: `
		/* Scanner left and video tools right on a wide window, stacked below that. */
		.tools-grid {
			display: grid;
			gap: 1.25rem 1rem;
			align-items: start;
		}
		@media (min-width: 80rem) {
			.tools-grid { grid-template-columns: minmax(0, 7fr) minmax(0, 5fr); }
		}

		.help { font-size: 0.8125rem; line-height: 1.4; }
		/* A plate's own title reads a step louder than the group label above it, like a lit menu entry. */
		.panel-title {
			font-size: 1rem;
			letter-spacing: 0.05em;
			color: var(--color-base-content);
		}

		/* Folder rows: label and hint on the left, the path well and its buttons on the right. */
		.field {
			display: grid;
			grid-template-columns: minmax(0, 14rem) minmax(0, 1fr);
			align-items: center;
			gap: 0.25rem 1.25rem;
			padding: 0.75rem 0;
		}
		.field + .field { border-top: 1px solid var(--hairline); }
		.field-label { font-size: 0.875rem; font-weight: 600; }

		/* A chosen folder sits in a recessed well, a slot in the plate. */
		.path {
			display: flex;
			align-items: center;
			gap: 0.5rem;
			min-width: 0;
			height: 2rem;
			padding: 0 0.75rem 0 0.625rem;
			border-radius: var(--radius-field);
			border: 1px solid var(--hairline);
			background: var(--well);
			box-shadow: inset 0 1px 3px rgb(0 0 0 / 0.35);
			font-family: var(--font-mono);
			font-size: 0.8125rem;
		}
		.path-icon {
			flex-shrink: 0;
			font-size: 0.875rem;
			color: color-mix(in oklab, var(--color-base-content) 45%, transparent);
		}
		.path.is-empty {
			font-family: var(--font-sans);
			color: color-mix(in oklab, var(--color-base-content) 50%, transparent);
		}

		/* Each plate's own button legend: where it stands on the left, its action on the right, on a recessed strip. */
		.panel-foot {
			display: flex;
			align-items: center;
			gap: 0.75rem;
			min-height: 3.25rem;
			padding: 0.5rem 0.625rem 0.5rem 1rem;
			border-top: 1px solid var(--hairline);
			border-radius: 0 0 calc(var(--radius-box) - 1px) calc(var(--radius-box) - 1px);
			background: color-mix(in oklab, var(--well) 45%, transparent);
			box-shadow: inset 0 1px 0 color-mix(in oklab, black 18%, transparent);
		}
		.status-line {
			display: flex;
			align-items: center;
			gap: 0.625rem;
			min-width: 0;
		}
		.status-text { font-size: 0.8125rem; letter-spacing: 0.06em; }

		.group-head {
			display: flex;
			align-items: flex-end;
			justify-content: space-between;
			gap: 1rem;
			padding: 0.125rem 0.25rem 0;
		}

		.tool-path {
			margin-top: 0.5rem;
			font-family: var(--font-mono);
			font-size: 0.75rem;
			white-space: nowrap;
			overflow: hidden;
			text-overflow: ellipsis;
			color: color-mix(in oklab, var(--color-base-content) 55%, transparent);
		}
	`,
})
export class ToolsComponent {
	settingsService = inject(SettingsService)

	// Chart issues scanner
	scanning = signal(false)
	/** The scanner's latest progress line, or its result once it finishes. */
	scanMessage = signal('')
	scanFinished = signal(false)
	/** 0..1 once the scanner reports "done/total", `null` while it is still counting charts. */
	scanProgress = signal<number | null>(null)
	scanErrorText = signal('')

	// External tools (yt-dlp, ffmpeg)
	readonly toolRows: ToolRow[] = [
		{
			id: 'yt-dlp',
			key: 'ytDlp',
			purpose: 'Finds and downloads music videos.',
			manualInstall: 'Install yt-dlp with your package manager; Bridge Hero finds it automatically.',
		},
		{
			id: 'ffmpeg',
			key: 'ffmpeg',
			purpose: 'Merges and trims downloaded videos to fit the chart.',
			manualInstall: 'Install ffmpeg with your package manager (brew install ffmpeg, apt install ffmpeg); Bridge Hero finds it automatically.',
		},
	]
	toolsStatus = signal<ToolsStatus | null>(null)
	toolsStatusError = signal('')
	installing = signal<ToolId | null>(null)
	installMessage = signal('')
	installPercent = signal<number | null>(null)
	installErrors = signal<Partial<Record<ToolId, string>>>({})

	readyToolCount = computed(() => {
		const status = this.toolsStatus()
		return status ? this.toolRows.filter(row => status[row.key].installed).length : null
	})

	/** The last finished scan's counts, read from the scanner's "N issues found in M charts." result line. */
	scanResult = computed(() => {
		if (this.scanning() || !this.scanFinished() || this.scanErrorText()) {
			return null
		}
		const counts = /([\d,]+)\s+issues?\s+found\s+in\s+([\d,]+)\s+charts?/i.exec(this.scanMessage())
		return counts ? { issues: Number(counts[1].replace(/,/g, '')), charts: Number(counts[2].replace(/,/g, '')) } : null
	})

	/** The header's star-power tube: the issue scan while it runs, else a tool install, else nothing. */
	headerProgress = computed<number | null | undefined>(() => {
		if (this.scanning()) {
			return this.scanProgress()
		}
		if (this.installing()) {
			const percent = this.installPercent()
			return percent === null ? null : percent / 100
		}
		return undefined
	})
	headerProgressLabel = computed(() => this.scanning() ? 'Scanning charts for issues' : `Installing ${this.installing() ?? ''}`)

	constructor() {
		window.electron.on.updateIssueScan(({ status, message }) => {
			if (status === 'progress') {
				this.scanning.set(true)
				this.scanMessage.set(message)
				const counts = /(\d+)\s*\/\s*(\d+)/.exec(message)
				this.scanProgress.set(counts && Number(counts[2]) > 0 ? Number(counts[1]) / Number(counts[2]) : null)
			} else if (status === 'error') {
				this.scanning.set(false)
				this.scanMessage.set('')
				this.scanErrorText.set(message)
			} else if (status === 'done') {
				this.scanning.set(false)
				this.scanFinished.set(true)
				this.scanMessage.set(message)
			}
		})

		window.electron.on.toolInstallProgress(({ tool, message, percent }) => {
			if (tool === this.installing()) {
				this.installMessage.set(message)
				this.installPercent.set(percent === null ? null : Math.min(100, Math.max(0, percent)))
			}
		})

		this.refreshToolsStatus()
	}

	openIssueScanDirectory() {
		if (this.settingsService.issueScanDirectory) {
			window.electron.emit.showFolder(this.settingsService.issueScanDirectory)
		}
	}

	async getIssueScanDirectory() {
		const result = await window.electron.invoke.showOpenDialog({
			title: 'Choose issue scan folder',
			defaultPath: this.settingsService.issueScanDirectory || '',
			properties: ['openDirectory'],
		})

		if (result.canceled === false) {
			this.settingsService.issueScanDirectory = result.filePaths[0]
		}
	}

	openSpreadsheetOutputDirectory() {
		if (this.settingsService.spreadsheetOutputDirectory) {
			window.electron.emit.showFolder(this.settingsService.spreadsheetOutputDirectory)
		}
	}

	async getSpreadsheetOutputDirectory() {
		const result = await window.electron.invoke.showOpenDialog({
			title: 'Choose spreadsheet output folder',
			defaultPath: this.settingsService.spreadsheetOutputDirectory || '',
			properties: ['openDirectory'],
		})

		if (result.canceled === false) {
			this.settingsService.spreadsheetOutputDirectory = result.filePaths[0]
		}
	}

	async scanIssues() {
		if (this.settingsService.issueScanDirectory && this.settingsService.spreadsheetOutputDirectory) {
			this.scanning.set(true)
			this.scanFinished.set(false)
			this.scanErrorText.set('')
			this.scanMessage.set('Looking for charts…')
			this.scanProgress.set(null)
			window.electron.emit.scanIssues()
		}
	}

	async refreshToolsStatus() {
		try {
			this.toolsStatus.set(await window.electron.invoke.toolsStatus())
			this.toolsStatusError.set('')
		} catch (err) {
			this.toolsStatusError.set(err instanceof Error ? err.message : String(err))
		}
	}

	async installTool(id: ToolId) {
		if (this.installing()) {
			return
		}
		this.installing.set(id)
		this.installMessage.set(`Starting ${id} download…`)
		this.installPercent.set(null)
		this.installErrors.update(errors => ({ ...errors, [id]: undefined }))
		try {
			await window.electron.invoke.toolsInstall(id)
		} catch (err) {
			const message = err instanceof Error ? err.message : String(err)
			this.installErrors.update(errors => ({ ...errors, [id]: message }))
		} finally {
			this.installing.set(null)
			await this.refreshToolsStatus()
		}
	}

	toolSourceText(info: ToolInfo) {
		if (!info.installed) {
			return 'Not installed'
		}
		return info.source === 'bridgeHero' ? 'Installed by Bridge Hero' : 'Found on your system'
	}
}
