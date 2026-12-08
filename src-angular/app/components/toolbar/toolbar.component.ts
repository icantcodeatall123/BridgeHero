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
		.titlebar {
			background: linear-gradient(to bottom, color-mix(in oklab, var(--color-base-content) 5%, var(--color-base-200)), var(--color-base-300));
			box-shadow: inset 0 -1px 0 var(--hairline), 0 1px 0 var(--trim-lo);
			position: relative;
			z-index: 2;
		}
		.brand {
			display: flex;
			align-items: center;
			gap: 0.5rem;
			padding: 0 1.25rem 0 0.875rem;
			color: var(--color-base-content);
		}
		.brand-mark {
			width: 1.5rem;
			height: 1.5rem;
			filter: drop-shadow(0 2px 3px rgb(0 0 0 / 0.45));
			transition: transform 220ms var(--ease-out-quint);
		}
		.brand:hover .brand-mark { transform: rotate(-10deg) scale(1.08); }
		.brand-word {
			font-family: var(--font-display);
			font-size: 1.3125rem;
			line-height: 1;
			letter-spacing: 0.01em;
			white-space: nowrap;
			text-shadow: 0 1px 0 rgb(0 0 0 / 0.5);
		}
		/* The wordmark's capitals share the tab labels' centre line: its box is trimmed to the capitals, so the bar
		   centres the letters themselves rather than the display face's lopsided line box. */
		@supports (text-box: trim-both cap alphabetic) {
			.brand-word { text-box: trim-both cap alphabetic; }
		}
		@supports not (text-box: trim-both cap alphabetic) {
			.brand-word { transform: translateY(1px); }
		}
		/* Flame orange reads on dark grounds; on light ones it is pulled towards the text colour to keep its contrast. */
		.brand-hero { color: color-mix(in oklab, var(--color-primary) 85%, var(--color-base-content)); }
		.tab-link {
			position: relative;
			display: flex;
			align-items: center;
			padding: 0 0.8rem;
			font-family: var(--font-menu);
			font-size: 0.9375rem;
			font-weight: 700;
			text-transform: uppercase;
			letter-spacing: 0.06em;
			color: color-mix(in oklab, var(--color-base-content) 58%, transparent);
			transition: color 150ms ease-out;
		}
		.tab-link:hover { color: color-mix(in oklab, var(--color-base-content) 88%, transparent); }
		.tab-link.is-active {
			color: var(--color-base-content);
			text-shadow: 0 0 14px color-mix(in oklab, var(--color-primary) 45%, transparent);
		}
		/* The active tab sits under a spot: a lit bar with a soft pool of light above it. */
		.tab-link::before {
			content: '';
			position: absolute;
			inset: 0;
			background: radial-gradient(60% 90% at 50% 100%, color-mix(in oklab, var(--color-primary) 22%, transparent), transparent 75%);
			opacity: 0;
			transition: opacity 200ms ease-out;
			pointer-events: none;
		}
		.tab-link::after {
			content: '';
			position: absolute;
			left: 0.5rem;
			right: 0.5rem;
			bottom: 0;
			height: 3px;
			border-radius: 3px 3px 0 0;
			background: linear-gradient(90deg, transparent, var(--color-primary) 22%, color-mix(in oklab, white 25%, var(--color-primary)) 50%, var(--color-primary) 78%, transparent);
			transform: scaleX(0);
			transition: transform 220ms var(--ease-out-expo);
		}
		.tab-link.is-active::before { opacity: 1; }
		.tab-link.is-active::after { transform: scaleX(1); }
		.downloads-chip {
			display: flex;
			align-items: center;
			gap: 0.45rem;
			padding: 0 0.85rem;
			font-size: 0.8125rem;
			font-variant-numeric: tabular-nums;
			color: color-mix(in oklab, var(--color-base-content) 82%, transparent);
		}
		.downloads-chip:hover { color: var(--color-base-content); }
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
		@media (prefers-reduced-motion: reduce) {
			.brand-mark, .tab-link::after { transition: none; }
		}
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
