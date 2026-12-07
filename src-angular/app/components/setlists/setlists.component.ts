import { DecimalPipe } from '@angular/common'
import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core'
import { Router } from '@angular/router'

import { MatchCandidate, SetlistGame } from '../../../../src-shared/interfaces/setlists.interface'
import { removeStyleTags } from '../../../../src-shared/UtilFunctions'
import { SearchService } from '../../core/services/search.service'
import { formatBytes, FranchiseFilter, ReviewRow, SetlistsService, StatusFilter } from '../../core/services/setlists.service'
import { MarqueeComponent } from '../shared/marquee/marquee.component'

@Component({
	selector: 'app-setlists',
	standalone: true,
	imports: [MarqueeComponent, DecimalPipe],
	templateUrl: './setlists.component.html',
	changeDetection: ChangeDetectionStrategy.OnPush,
	styles: `
		:host { display: flex; flex-direction: column; flex: 1 1 auto; min-height: 0; }
		.game-tile { transition: background-color 150ms ease-out, box-shadow 150ms ease-out; }
		.game-tile[aria-pressed='true'] {
			background: color-mix(in oklab, var(--color-primary) 9%, var(--color-base-200));
			box-shadow: inset 0 0 0 1.5px var(--color-primary);
		}
		.owned-track { height: 5px; border-radius: 2px; background: color-mix(in oklab, var(--color-base-content) 12%, transparent); overflow: hidden; }
		.owned-fill { height: 100%; background: var(--color-primary); }
		.review-row { content-visibility: auto; contain-intrinsic-size: auto 48px; }
		.review-row.row-off td:not(:first-child) { opacity: 0.72; }
		.group-row th { position: sticky; top: 2.1rem; z-index: 1; background: var(--color-base-300); }
		.skeleton-line { height: 0.75rem; border-radius: 3px; background: color-mix(in oklab, var(--color-base-content) 8%, transparent); }
	`,
})
export class SetlistsComponent {
	readonly setlists = inject(SetlistsService)
	private router = inject(Router)
	private searchService = inject(SearchService)

	readonly franchises: { value: FranchiseFilter; label: string }[] = [
		{ value: 'all', label: 'All games' },
		{ value: 'Guitar Hero', label: 'Guitar Hero' },
		{ value: 'Rock Band', label: 'Rock Band' },
	]
	readonly statusFilters: { value: StatusFilter; label: string; bulb: string }[] = [
		{ value: 'all', label: 'All', bulb: '' },
		{ value: 'matched', label: 'Official', bulb: 'bulb-lit' },
		{ value: 'fallback', label: 'Fallback', bulb: 'bulb-half' },
		{ value: 'missing', label: 'Missing', bulb: 'bulb-hollow' },
		{ value: 'owned', label: 'In library', bulb: 'bulb-owned' },
		{ value: 'error', label: 'Errors', bulb: 'bulb-struck' },
	]
	readonly brokenIcons = signal<Set<string>>(new Set())
	readonly formatBytes = formatBytes

	readonly reviewing = computed(() => this.setlists.resolveStarted())

	readonly groups = computed(() => {
		const byFranchise = new Map<string, SetlistGame[]>()
		for (const game of this.setlists.visibleGames()) {
			const list = byFranchise.get(game.franchise) ?? []
			list.push(game)
			byFranchise.set(game.franchise, list)
		}
		return [...byFranchise].map(([franchise, games]) => ({ franchise, games }))
	})

	readonly marqueeTitle = computed(() => {
		const picked = this.setlists.pickedGames()
		if (picked.length === 0) return 'Setlists'
		if (picked.length === 1) return picked[0].name
		return `${picked.length} games`
	})

	readonly marqueeProgress = computed<number | null | undefined>(() => {
		const resolving = this.setlists.resolving()
		if (resolving) return resolving.total ? resolving.done / resolving.total : null
		const batch = this.setlists.batchProgress()
		if (batch && !batch.finished) return batch.fraction
		return undefined
	})

	readonly progressLabel = computed(() => (this.setlists.resolving() ? 'Finding charts' : 'Downloading setlist'))

	/** Review rows with a group header before each game/part run. */
	readonly reviewItems = computed(() => {
		const items: ({ kind: 'group'; key: string; label: string; count: number } | { kind: 'row'; row: ReviewRow })[] = []
		// Within each game and part, what needs a decision comes first: failures, missing, fallbacks, official, owned.
		const rank: Record<string, number> = { error: 0, missing: 1, fallback: 2, matched: 3, owned: 4 }
		const rows = [...this.setlists.visibleRows()].sort((a, b) =>
			a.gameId === b.gameId && a.part === b.part ? rank[a.status] - rank[b.status] || a.index - b.index : 0)
		const groupCounts = new Map<string, number>()
		for (const row of rows) {
			const key = `${row.gameId}:${row.part}`
			groupCounts.set(key, (groupCounts.get(key) ?? 0) + 1)
		}
		let lastKey = ''
		for (const row of rows) {
			const key = `${row.gameId}:${row.part}`
			if (key !== lastKey) {
				const game = this.setlists.gamesById().get(row.gameId)
				items.push({ kind: 'group', key, label: `${game?.name ?? row.gameId} · ${row.part === 'disc' ? 'On disc' : 'DLC'}`, count: groupCounts.get(key) ?? 0 })
				lastKey = key
			}
			items.push({ kind: 'row', row })
		}
		return items
	})

	readonly visibleSelectable = computed(() => this.setlists.visibleRows().filter(r => this.setlists.canSelect(r)))
	readonly allVisibleSelected = computed(() => {
		const rows = this.visibleSelectable()
		return rows.length > 0 && rows.every(r => r.selected)
	})

	readonly spaceWarning = computed(() => {
		const free = this.setlists.freeSpace()?.freeBytes
		return free !== null && free !== undefined && this.setlists.selectedBytes() > free
	})

	readonly downloadBlockedReason = computed(() => {
		if (this.setlists.selectedRows().length === 0) return 'Select at least one song.'
		if (this.setlists.freeSpace() && !this.setlists.freeSpace()!.folder) return 'Choose a library folder in Settings first.'
		return null
	})

	iconUrl(icon: string) {
		return `https://sources.clonehero.net/icons/${icon}.png`
	}

	iconFailed(icon: string) {
		this.brokenIcons.update(set => new Set(set).add(icon))
	}

	initials(game: SetlistGame) {
		return game.name
			.replace(/[:\-–]/g, ' ')
			.split(/\s+/)
			.filter(w => /^[A-Z0-9]/.test(w))
			.map(w => w[0])
			.join('')
			.slice(0, 3)
	}

	developers(game: SetlistGame) {
		// Entries are exact Chorus Encore charter strings (e.g. "Beenox, Neversoft"); show each studio once.
		return [...new Set(game.developers.flatMap(d => d.split(',')).map(d => d.trim()).filter(Boolean))].join(', ')
	}

	ownedShare(game: SetlistGame) {
		const total = game.discCount + game.dlcCount
		return total ? Math.min(1, game.downloadedCount / total) : 0
	}

	bulbClass(row: ReviewRow) {
		switch (row.status) {
			case 'matched': return 'bulb-lit'
			case 'fallback': return 'bulb-half'
			case 'owned': return 'bulb-owned'
			case 'error': return 'bulb-struck'
			default: return 'bulb-hollow'
		}
	}

	statusText(row: ReviewRow) {
		switch (row.status) {
			case 'matched': return 'Official chart found'
			case 'fallback': return 'Fallback chart found'
			case 'owned': return 'Already in your library'
			case 'error': return 'Lookup failed'
			default: return 'Not found'
		}
	}

	tierLabel(candidate: MatchCandidate) {
		switch (candidate.tier) {
			case 'official': return 'Official chart'
			case 'otherOfficial': {
				const game = candidate.chart.icon ? this.setlists.gameByIcon().get(candidate.chart.icon) : undefined
				return game ? `From ${game.name}` : 'Official chart, other game'
			}
			default: return 'Community chart'
		}
	}

	charter(candidate: MatchCandidate) {
		return removeStyleTags(candidate.chart.charter ?? '') || 'Unknown charter'
	}

	optionLabel(candidate: MatchCandidate) {
		const extra = candidate.variant.length ? ` · ${candidate.variant.join(', ')}` : candidate.fullBand ? ' · full band' : ''
		return `${this.charter(candidate)} · ${this.tierLabel(candidate)}${extra}`
	}

	confidenceNote(row: ReviewRow, candidate: MatchCandidate) {
		const chart = `${removeStyleTags(candidate.chart.name ?? '')} by ${removeStyleTags(candidate.chart.artist ?? '')}`
		if (candidate.variant.length) return `This chart is marked ${candidate.variant.join(', ')}: ${chart}. Check it is the version you want.`
		if (!candidate.exactTitle || !candidate.exactArtist) return `Closest match, not exact: ${chart}. It starts unchecked.`
		return ''
	}

	onPickChange(row: ReviewRow, event: Event) {
		this.setlists.setPick(row.key, (event.target as HTMLSelectElement).value)
	}

	onRowCheck(row: ReviewRow, event: Event) {
		this.setlists.setRowSelected(row.key, (event.target as HTMLInputElement).checked)
	}

	searchInBrowse(row: ReviewRow) {
		this.searchService.searchValue.set(`${row.title} ${row.artist}`)
		this.searchService.search(`${row.title} ${row.artist}`).subscribe()
		this.router.navigate(['/browse'])
	}

	openFolder(path: string) {
		window.electron.emit.showFolder(path)
	}

	onGameQuery(event: Event) {
		this.setlists.gameQuery.set((event.target as HTMLInputElement).value)
	}

	onSongQuery(event: Event) {
		this.setlists.songQuery.set((event.target as HTMLInputElement).value)
	}
}
