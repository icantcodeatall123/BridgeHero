import { NgClass } from '@angular/common'
import { ChangeDetectionStrategy, Component, computed, inject, OnInit, signal } from '@angular/core'
import { RouterLink, RouterLinkActive } from '@angular/router'

import { DownloadService } from '../../core/services/download.service'

@Component({
	selector: 'app-toolbar',
	standalone: true,
	imports: [RouterLink, RouterLinkActive, NgClass],
	templateUrl: './toolbar.component.html',
	changeDetection: ChangeDetectionStrategy.OnPush,
	styles: `
		/* Amber reads on dark grounds; on light ones it is pulled towards the text colour to keep its contrast. */
		.wordmark-hero { color: color-mix(in oklab, var(--color-primary) 78%, var(--color-base-content)); }
		.tab-link {
			position: relative;
			display: flex;
			align-items: center;
			padding: 0 0.85rem;
			font-size: 0.8125rem;
			font-weight: 600;
			letter-spacing: 0.01em;
			color: color-mix(in oklab, var(--color-base-content) 62%, transparent);
			transition: color 150ms ease-out;
		}
		.tab-link:hover { color: var(--color-base-content); }
		.tab-link.is-active { color: var(--color-base-content); }
		.tab-link::after {
			content: '';
			position: absolute;
			left: 0.85rem;
			right: 0.85rem;
			bottom: 0;
			height: 2px;
			border-radius: 2px 2px 0 0;
			background: var(--color-primary);
			transform: scaleX(0);
			transition: transform 180ms cubic-bezier(0.16, 1, 0.3, 1);
		}
		.tab-link.is-active::after { transform: scaleX(1); }
		.window-btn {
			width: 2.875rem;
			display: grid;
			place-items: center;
			font-size: 0.85rem;
			color: color-mix(in oklab, var(--color-base-content) 75%, transparent);
			transition: background-color 120ms ease-out, color 120ms ease-out;
		}
		.window-btn:hover { background: color-mix(in oklab, var(--color-base-content) 9%, transparent); color: var(--color-base-content); }
		.window-btn-close:hover { background: #c42b1c; color: #fff; }
	`,
})
export class ToolbarComponent implements OnInit {
	private downloadService = inject(DownloadService)

	readonly tabs = [
		{ path: '/browse', label: 'Browse' },
		{ path: '/setlists', label: 'Setlists' },
		{ path: '/library', label: 'Library' },
		{ path: '/video-sync', label: 'Video' },
		{ path: '/art-studio', label: 'Art' },
		{ path: '/lyrics', label: 'Lyrics' },
		{ path: '/tools', label: 'Tools' },
		{ path: '/settings', label: 'Settings' },
	]

	isMaximized = signal(false)
	updateAvailable = signal<'yes' | 'no' | 'error' | 'ready'>('no')

	private current = computed(() => this.downloadService.downloads().filter(d => !d.stale))
	totalDownloads = computed(() => this.current().length)
	finishedDownloads = computed(() => this.current().filter(d => d.type === 'done').length)
	activeDownloads = computed(() => this.current().filter(d => d.type === 'good').length)

	async ngOnInit() {
		this.isMaximized.set(await window.electron.invoke.isMaximized())
		window.electron.on.minimized(() => this.isMaximized.set(false))
		window.electron.on.maximized(() => this.isMaximized.set(true))
		window.electron.on.updateAvailable(result => this.updateAvailable.set(result !== null ? 'yes' : 'no'))
		window.electron.on.updateError(() => this.updateAvailable.set('error'))
		window.electron.on.updateDownloaded(() => this.updateAvailable.set('ready'))
		this.updateAvailable.set(await window.electron.invoke.getUpdateAvailable())
	}

	minimize() {
		window.electron.emit.minimize()
	}

	async toggleMaximized() {
		if (await window.electron.invoke.isMaximized()) {
			window.electron.emit.restore()
		} else {
			window.electron.emit.maximize()
		}
		this.isMaximized.set(!this.isMaximized())
	}

	close() {
		window.electron.emit.quit()
	}
}
