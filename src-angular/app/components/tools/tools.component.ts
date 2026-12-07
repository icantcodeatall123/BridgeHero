import { Component, computed, inject, signal } from '@angular/core'

import { SettingsService } from 'src-angular/app/core/services/settings.service'
import { ToolInfo, ToolsStatus } from 'src-shared/interfaces/setlists.interface'

import { MarqueeComponent } from '../shared/marquee/marquee.component'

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
	imports: [MarqueeComponent],
	templateUrl: './tools.component.html',
	host: { class: 'flex flex-col flex-1 min-h-0' },
	styles: `
		.field {
			display: grid;
			grid-template-columns: minmax(0, 14rem) minmax(0, 1fr);
			gap: 0.25rem 1.5rem;
			padding: 0.75rem 0;
		}
		.field + .field, .tool-row + .tool-row {
			border-top: 1px solid color-mix(in oklab, var(--color-base-content) 7%, transparent);
		}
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

	/** The marquee's bulb row: the issue scan while it runs, else a tool install, else nothing. */
	marqueeProgress = computed<number | null | undefined>(() => {
		if (this.scanning()) {
			return this.scanProgress()
		}
		if (this.installing()) {
			const percent = this.installPercent()
			return percent === null ? null : percent / 100
		}
		return undefined
	})
	marqueeProgressLabel = computed(() => this.scanning() ? 'Scanning charts for issues' : `Installing ${this.installing() ?? ''}`)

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
			this.scanMessage.set('Looking for charts...')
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
		this.installMessage.set(`Starting ${id} download...`)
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
