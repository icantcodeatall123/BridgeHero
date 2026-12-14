import { DecimalPipe } from '@angular/common'
import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core'
import { Router } from '@angular/router'

import { MatchCandidate, SetlistGame, SetlistPart } from '../../../../src-shared/interfaces/setlists.interface'
import { removeStyleTags } from '../../../../src-shared/UtilFunctions'
import { SearchService } from '../../core/services/search.service'
import { formatBytes, FranchiseFilter, ReviewRow, SetlistsService, StatusFilter } from '../../core/services/setlists.service'
import { PageHeaderComponent } from '../shared/page-header/page-header.component'
import { rangeKeys } from '../../core/range-select'

@Component({
	selector: 'app-setlists',
	standalone: true,
	imports: [PageHeaderComponent, DecimalPipe],
	templateUrl: './setlists.component.html',
	changeDetection: ChangeDetectionStrategy.OnPush,
	styles: `
		:host { display: flex; flex-direction: column; flex: 1 1 auto; min-height: 0; }

		/* ── Game picker: a menu grid of game cards ── */
		/* The cards run from page gutter to page gutter, like the header above and the prompt bar below, and the
		   scrollbar lives in the right gutter instead of taking its width out of the grid. The scroller is a gutter
		   wider than the page column on both sides; what it scrolls is one column sized to the page column itself
		   (100cqw of .picker), whatever the scrollbar measures, so the grid never moves when the scrollbar comes or
		   goes and an empty state centres on the page. The spare room on the left is what lets a picked card's ring,
		   its glow and the focus outline show whole: a scroller that starts at the card's edge cuts them off. */
		.picker { display: flex; flex: 1 1 0; min-height: 0; container-type: inline-size; }
		.picker-scroll { flex: 1 1 auto; min-width: 0; margin-inline: -1rem; padding-inline-start: 1rem; overflow: hidden auto; }
		.picker-column { display: flex; flex-direction: column; width: 100cqw; min-height: 100%; }
		.shelf-title { display: flex; align-items: center; gap: 0.6rem; letter-spacing: 0.08em; }
		.shelf-title::after {
			content: '';
			flex: 1;
			height: 1px;
			background: linear-gradient(90deg, var(--hairline), transparent);
		}
		.shelf-count {
			font-size: 0.75rem;
			line-height: 1;
			padding: 0.2rem 0.45rem;
			border-radius: 999px;
			background: color-mix(in oklab, var(--color-base-content) 8%, transparent);
			color: color-mix(in oklab, var(--color-base-content) 70%, transparent);
			font-variant-numeric: tabular-nums;
		}
		.card-grid { display: grid; gap: 0.75rem; grid-template-columns: repeat(auto-fill, minmax(19rem, 1fr)); }

		.game-card {
			position: relative;
			display: flex;
			flex-direction: column;
			border-radius: var(--radius-box);
			border: 1px solid var(--hairline);
			background: linear-gradient(to bottom, var(--plate-hi), var(--plate) 3rem);
			box-shadow: inset 0 1px 0 var(--trim-hi), 0 10px 24px -18px rgb(0 0 0 / 0.7);
			transition: border-color 150ms ease-out, box-shadow 150ms ease-out, background-color 150ms ease-out;
		}
		.game-card:hover { border-color: color-mix(in oklab, var(--color-base-content) 20%, transparent); }
		/* Picked: the card lights up like the highlighted song, a band fading right inside a primary ring. */
		.game-card.is-picked {
			border-color: color-mix(in oklab, var(--color-primary) 70%, transparent);
			background:
				linear-gradient(90deg, color-mix(in oklab, var(--color-primary) 22%, transparent), color-mix(in oklab, var(--color-primary) 7%, transparent) 60%, color-mix(in oklab, var(--color-primary) 3%, transparent)),
				linear-gradient(to bottom, var(--plate-hi), var(--plate) 3rem);
			box-shadow:
				inset 0 1px 0 color-mix(in oklab, var(--color-primary) 45%, transparent),
				0 0 0 1px color-mix(in oklab, var(--color-primary) 40%, transparent),
				0 12px 28px -16px color-mix(in oklab, var(--color-primary) 60%, transparent);
		}
		/* The icon and the pick mark hang from the top; the text column takes the card's full height so the counts
		   can sit on its floor (see .game-counts). */
		.game-card-hit {
			display: flex;
			flex: 1 1 auto;
			align-items: stretch;
			gap: 0.85rem;
			width: 100%;
			padding: 0.85rem 0.85rem 0.75rem;
			text-align: left;
			border-radius: var(--radius-box);
			cursor: pointer;
		}
		.game-icon {
			display: grid;
			place-items: center;
			align-self: flex-start;
			flex-shrink: 0;
			width: 3rem;
			height: 3rem;
			filter: drop-shadow(0 2px 3px rgb(0 0 0 / 0.45));
		}
		.game-icon > img { width: 100%; height: 100%; object-fit: contain; }
		.game-initials {
			display: grid;
			place-items: center;
			width: 100%;
			height: 100%;
			border-radius: 999px;
			background: var(--well);
			box-shadow: inset 0 0 0 1px var(--hairline);
			font-family: var(--font-menu);
			font-weight: 800;
			font-size: 1rem;
			letter-spacing: 0.02em;
		}
		.game-text { display: flex; flex: 1 1 0; flex-direction: column; min-width: 0; }
		.game-name {
			display: -webkit-box;
			-webkit-line-clamp: 2;
			-webkit-box-orient: vertical;
			overflow: hidden;
			font-family: var(--font-menu);
			font-weight: 700;
			font-size: 1.1875rem;
			line-height: 1.12;
			/* the game's own casing ("Rocks the 80s"), not menu capitals */
			letter-spacing: 0.01em;
		}
		/* Pinned to the floor of the card, so the counts of every card in a row sit on one line however many lines
		   the names above them take. */
		.game-counts {
			display: flex;
			flex-wrap: wrap;
			align-items: baseline;
			gap: 0.25rem 0.85rem;
			margin-top: auto;
			padding-top: 0.45rem;
			font-size: 0.75rem;
			color: color-mix(in oklab, var(--color-base-content) 62%, transparent);
		}
		.game-counts b { font-size: 0.9375rem; font-weight: 700; color: var(--color-base-content); font-variant-numeric: tabular-nums; }
		.pick-mark {
			display: grid;
			place-items: center;
			align-self: flex-start;
			flex-shrink: 0;
			width: 1.375rem;
			height: 1.375rem;
			border-radius: 999px;
			font-size: 0.875rem;
			color: transparent;
			box-shadow: inset 0 0 0 1.5px color-mix(in oklab, var(--color-base-content) 30%, transparent);
			transition: background-color 150ms ease-out, box-shadow 150ms ease-out, color 150ms ease-out;
		}
		.game-card:not(.is-picked):hover .pick-mark { box-shadow: inset 0 0 0 1.5px color-mix(in oklab, var(--color-primary) 75%, transparent); }
		.is-picked .pick-mark {
			background: var(--color-primary);
			color: var(--color-primary-content);
			box-shadow: inset 0 1px 0 rgb(255 255 255 / 0.35), 0 0 0 3px color-mix(in oklab, var(--color-primary) 22%, transparent);
		}
		.game-card-foot {
			display: flex;
			align-items: center;
			gap: 0.5rem;
			min-height: 2.125rem;
			padding: 0.35rem 0.85rem;
			border-top: 1px solid var(--hairline);
		}
		.part-toggle { display: inline-flex; align-items: center; gap: 0.35rem; font-size: 0.75rem; cursor: pointer; }

		/* Library share: five gold stars next to the exact numbers. Like the note gems, a star is 0.75rem with no gap:
		   a whole number of device pixels at 100, 125, 150 and 200% scaling, so the five are drawn alike and evenly
		   spaced (13px stars a pixel apart are 17.5 device pixels apart at 125%, alternately 17 and 18). The star
		   shape stops short of its box, which is the space between them. */
		.stars { display: inline-flex; flex-shrink: 0; }
		.star { width: 0.75rem; height: 0.75rem; fill: color-mix(in oklab, var(--color-base-content) 22%, transparent); }
		.star.is-on { fill: var(--color-warning); filter: drop-shadow(0 1px 0 rgb(0 0 0 / 0.35)); }

		/* Placeholders while the setlists load or the lookup runs: still shapes, no shimmer. */
		.ghost-line { height: 0.7rem; border-radius: 999px; background: color-mix(in oklab, var(--color-base-content) 8%, transparent); }
		.ghost-line.is-thin { height: 0.5rem; background: color-mix(in oklab, var(--color-base-content) 5%, transparent); }
		.ghost-disc { width: 3rem; height: 3rem; border-radius: 999px; flex-shrink: 0; background: color-mix(in oklab, var(--color-base-content) 6%, transparent); }
		/* Lookup placeholders take the shape of the plate rows that replace them: the gem stands in the status column
		   (after the 2.5rem tick-box column, inside the cell's 0.75rem padding) and the lines start where the song
		   titles will, so nothing jumps sideways when the songs arrive. */
		.ghost-row {
			display: flex;
			align-items: center;
			gap: 1.5rem;
			padding: 0.625rem 0.75rem 0.625rem 3.25rem;
			border-radius: 0.375rem;
			background: color-mix(in oklab, var(--color-base-content) 3.5%, transparent);
		}

		/* ── Review ── */
		.panel-head { border-bottom: 1px solid var(--hairline); }
		.review-table thead th { height: 2.25rem; }
		.review-row { content-visibility: auto; contain-intrinsic-size: auto 52px; }
		/* Unticked songs dim their content, not the cell, so the row's plate stays one even surface. */
		.review-row.row-off td:not(:first-child) > * { opacity: 0.72; }
		/* Most of a setlist is ticked at once, so its lit plates are softer than the single highlighted song elsewhere:
		   a column of full-strength bands with bright top edges would turn the whole table orange. */
		.review-table tbody tr.review-row.is-selected {
			background: linear-gradient(90deg, color-mix(in oklab, var(--color-primary) 17%, transparent), color-mix(in oklab, var(--color-primary) 6%, transparent) 45%, color-mix(in oklab, var(--color-primary) 2%, transparent));
		}
		.review-table tbody tr.review-row.is-selected:hover {
			background: linear-gradient(90deg, color-mix(in oklab, var(--color-primary) 24%, transparent), color-mix(in oklab, var(--color-primary) 9%, transparent) 45%, color-mix(in oklab, var(--color-primary) 3%, transparent));
		}
		.review-table tbody tr.review-row.is-selected > td,
		.review-table tbody tr.review-row.is-selected:hover > td {
			box-shadow: inset 0 1px 0 color-mix(in oklab, var(--color-primary) 28%, transparent);
		}
		/* The "no songs in this view" row is not a song: no plate, no hover wash. */
		.empty-row > td, .empty-row:hover > td { background: transparent; }
		/* Game · part section rows, like the artist headers in a game's song list. */
		.group-row th {
			position: sticky;
			top: 2.25rem;
			z-index: 1;
			padding-block: 0.45rem;
			border-radius: 0.375rem;
			background: linear-gradient(to bottom, color-mix(in oklab, var(--color-base-content) 7%, var(--color-base-200)), color-mix(in oklab, var(--color-base-content) 3%, var(--color-base-200)));
			box-shadow: inset 0 1px 0 var(--trim-hi), inset 0 -1px 0 var(--hairline);
			font-family: var(--font-menu);
			font-weight: 700;
			font-size: 0.875rem;
			text-transform: uppercase;
			letter-spacing: 0.06em;
			color: var(--color-base-content);
		}
		.group-count {
			margin-left: 0.5rem;
			font-size: 0.75rem;
			color: color-mix(in oklab, var(--color-base-content) 58%, transparent);
			font-variant-numeric: tabular-nums;
		}
		/* A song with one candidate shows it as plain text, starting where the text inside a chart select starts
		   (the select's border plus its padding), so the charter names form one column. */
		.chart-single { padding-left: calc(0.75rem + var(--border, 1px)); }
		.check-tag {
			display: inline-flex;
			align-items: center;
			flex-shrink: 0;
			height: 1.25rem;
			padding: 0 0.4rem;
			border-radius: var(--radius-selector);
			border: 1px solid color-mix(in oklab, var(--color-warning) 55%, transparent);
			background: color-mix(in oklab, var(--color-warning) 10%, transparent);
			color: var(--color-warning);
			font-family: var(--font-menu);
			font-weight: 700;
			font-size: 0.6875rem;
			text-transform: uppercase;
			letter-spacing: 0.07em;
			cursor: help;
		}
		/* Picker cards whose whole setlist is already in the queue: present, but quieter, with a list mark. */
		.game-card.is-queued { opacity: 0.62; }
		.game-card.is-queued .game-card-hit { cursor: default; }
		.game-card.is-queued:hover { border-color: var(--hairline); }
		.is-queued .pick-mark {
			color: var(--color-base-content);
			background: color-mix(in oklab, var(--color-base-content) 12%, transparent);
			box-shadow: none;
		}
		.queue-tag {
			flex-shrink: 0;
			font-size: 0.6875rem;
			font-weight: 700;
			letter-spacing: 0.07em;
			color: color-mix(in oklab, var(--color-info) 80%, var(--color-base-content));
		}

		/* The queue, minimized on the picker: one plate between the cards and the prompt bar. */
		.queue-dock {
			display: flex;
			align-items: center;
			gap: 0.75rem;
			min-width: 0;
			padding: 0.4rem 0.5rem 0.4rem 0.85rem;
			border-radius: var(--radius-box);
			border: 1px solid color-mix(in oklab, var(--color-primary) 35%, var(--hairline));
			background: linear-gradient(90deg, color-mix(in oklab, var(--color-primary) 12%, var(--plate)), var(--plate) 55%);
			box-shadow: inset 0 1px 0 var(--trim-hi), 0 10px 24px -18px rgb(0 0 0 / 0.7);
		}
		.queue-dock-title { font-size: 0.875rem; font-weight: 700; letter-spacing: 0.06em; flex-shrink: 0; }

		/* A group header's remove button: quiet until the row is pointed at. */
		.group-remove {
			display: grid;
			place-items: center;
			width: 1.5rem;
			height: 1.5rem;
			border-radius: 999px;
			font-size: 0.75rem;
			color: color-mix(in oklab, var(--color-base-content) 50%, transparent);
			transition: background-color 120ms ease-out, color 120ms ease-out;
		}
		.group-remove:hover, .group-remove:focus-visible { background: color-mix(in oklab, var(--color-error) 18%, transparent); color: var(--color-error); }

		/* Where a song is in the download queue, in the size column. */
		.dl-state { display: inline-flex; align-items: center; gap: 0.25rem; font-weight: 600; }
		.dl-state.is-done { color: var(--color-success); }
		.dl-state.is-error { color: var(--color-error); cursor: help; }
		.dl-state.is-busy { color: var(--color-warning); }

		.batch-strip {
			display: flex;
			flex-wrap: wrap;
			align-items: center;
			gap: 0.4rem 0.85rem;
			padding: 0.5rem 0.75rem;
			border-top: 1px solid var(--hairline);
			background: color-mix(in oklab, var(--color-base-content) 3%, transparent);
		}

		/* Review status: the sentence over a note (the folder, or what blocks the download). On tight leading the
		   two lines fit the bar's 48px, so this bar is as tall as the one-line bars of every other screen. */
		.status-stack { display: flex; flex: 1 1 0; flex-direction: column; min-width: 0; }
		.status-stack > .prompt-status { line-height: 1.0625rem; }

		@media (prefers-reduced-motion: reduce) {
			.game-card, .pick-mark { transition: none; }
		}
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
	readonly statusFilters: { value: StatusFilter; label: string; gem: string }[] = [
		{ value: 'all', label: 'All', gem: '' },
		{ value: 'matched', label: 'Official', gem: 'gem-hit' },
		{ value: 'fallback', label: 'Fallback', gem: 'gem-half' },
		{ value: 'missing', label: 'Missing', gem: 'gem-miss' },
		{ value: 'owned', label: 'In library', gem: 'gem-owned' },
		{ value: 'error', label: 'Errors', gem: 'gem-error' },
	]
	readonly starSlots = [0, 1, 2, 3, 4]
	readonly ghostCards = [1, 2, 3, 4, 5, 6, 7, 8]
	readonly ghostRows = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]
	readonly brokenIcons = signal<Set<string>>(new Set())
	readonly formatBytes = formatBytes

	readonly reviewing = computed(() => this.setlists.view() === 'review')

	/** A lookup or a download is running in the queue. */
	readonly queueBusy = computed(() => !!this.setlists.resolving() || this.setlists.pendingLookups().length > 0 || (!!this.setlists.batchProgress() && !this.setlists.batchProgress()!.finished))

	/** The minimized queue in one line: its songs, the lookup and the downloads. */
	readonly queueSummary = computed(() => {
		const parts: string[] = []
		const rows = this.setlists.rows().length
		const games = new Set(this.setlists.rows().map(r => r.gameId)).size
		if (rows > 0) parts.push(`${rows.toLocaleString()} ${rows === 1 ? 'song' : 'songs'} from ${games} ${games === 1 ? 'game' : 'games'}`)
		if (this.setlists.resolving() || this.setlists.pendingLookups().length > 0) {
			const n = this.setlists.lookupSongCount()
			parts.push(n > 0 ? `looking up ${n.toLocaleString()} more` : 'looking up')
		} else if (this.setlists.resolveError()) {
			parts.push('the lookup stopped')
		}
		const batch = this.setlists.batchProgress()
		if (batch) {
			parts.push(batch.finished ? `${batch.done.toLocaleString()} of ${batch.total.toLocaleString()} downloaded` : `downloading ${batch.done.toLocaleString()} of ${batch.total.toLocaleString()}`)
			if (batch.errors > 0) parts.push(`${batch.errors.toLocaleString()} failed`)
		}
		const selected = this.setlists.selectedRows().length
		if (selected > 0) parts.push(`${selected.toLocaleString()} ready to download`)
		return parts.join(' · ')
	})

	/** The dock's tube: the running lookup, else the running downloads. */
	readonly dockProgress = computed<number | null>(() => {
		const resolving = this.setlists.resolving()
		if (resolving) return resolving.total ? resolving.done / resolving.total : 0
		const batch = this.setlists.batchProgress()
		return batch && !batch.finished ? batch.fraction : null
	})

	/** The games of the running lookup, by name. */
	readonly lookupNames = computed(() => this.setlists.activeLookup().map(r => this.setlists.gamesById().get(r.gameId)?.name ?? r.gameId).join(', '))

	readonly groups = computed(() => {
		const byFranchise = new Map<string, SetlistGame[]>()
		for (const game of this.setlists.visibleGames()) {
			const list = byFranchise.get(game.franchise) ?? []
			list.push(game)
			byFranchise.set(game.franchise, list)
		}
		return [...byFranchise].map(([franchise, games]) => ({ franchise, games }))
	})

	/** Songs of the catalog already downloaded into the library. */
	readonly libraryOwned = computed(() => this.setlists.games().reduce((sum, g) => sum + g.downloadedCount, 0))
	readonly libraryHasAny = computed(() => this.libraryOwned() > 0)

	/** Disc and DLC songs of the picked parts. */
	readonly pickedParts = computed(() => {
		let disc = 0
		let dlc = 0
		for (const [id, pick] of this.setlists.picks()) {
			const game = this.setlists.gamesById().get(id)
			if (!game) continue
			if (pick.disc) disc += game.discCount
			if (pick.dlc) dlc += game.dlcCount
		}
		return { disc, dlc }
	})

	readonly headerTitle = computed(() => {
		if (this.reviewing()) {
			const queued = this.setlists.queuedGames()
			if (queued.length === 1) return queued[0].name
			if (queued.length > 1) return `${queued.length} Games`
		}
		const picked = this.setlists.pickedGames()
		if (picked.length === 0) return 'Setlists'
		if (picked.length === 1) return picked[0].name
		return `${picked.length} Games`
	})

	/** The sticker counts what the title names: the catalog's games, or the songs of the picked setlist. */
	readonly headerBadge = computed<{ value: number; label: string } | null>(() => {
		const inReview = this.reviewing() && this.setlists.rows().length > 0
		const songs = inReview ? this.setlists.counts().all : this.setlists.pickedSongCount()
		if (inReview || this.setlists.picks().size > 0) return { value: songs, label: songs === 1 ? 'song' : 'songs' }
		const games = this.setlists.totals().games
		return games > 0 ? { value: games, label: games === 1 ? 'game' : 'games' } : null
	})

	readonly headerProgress = computed<number | null | undefined>(() => {
		const resolving = this.setlists.resolving()
		if (resolving) return resolving.total ? resolving.done / resolving.total : null
		const batch = this.setlists.batchProgress()
		if (batch && !batch.finished) return batch.fraction
		return undefined
	})

	/** Failed downloads drawn red at the end of the filled tube. */
	readonly headerErrorShare = computed(() => {
		if (this.setlists.resolving()) return 0
		const batch = this.setlists.batchProgress()
		if (!batch || batch.finished || batch.errors === 0) return 0
		const filled = batch.fraction * batch.total
		return filled > 0 ? Math.min(1, batch.errors / filled) : 0
	})

	readonly progressLabel = computed(() => (this.setlists.resolving() ? 'Finding charts' : 'Downloading setlist'))

	/** Review rows with a group header before each game/part run. */
	readonly reviewItems = computed(() => {
		const items: ({ kind: 'group'; key: string; label: string; count: number; gameId: string; part: SetlistPart } | { kind: 'row'; row: ReviewRow })[] = []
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
				items.push({ kind: 'group', key, label: `${game?.name ?? row.gameId} · ${row.part === 'disc' ? 'On disc' : 'DLC'}`, count: groupCounts.get(key) ?? 0, gameId: row.gameId, part: row.part })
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

	/** A status filter or a song query hides part of the review. */
	readonly filtered = computed(() => this.setlists.statusFilter() !== 'all' || this.setlists.songQuery().trim() !== '')

	readonly spaceWarning = computed(() => {
		const free = this.setlists.freeSpace()?.freeBytes
		return free !== null && free !== undefined && this.setlists.selectedBytes() > free
	})

	readonly noLibraryFolder = computed(() => !!this.setlists.freeSpace() && !this.setlists.freeSpace()!.folder)

	readonly downloadBlockedReason = computed(() => {
		if (this.setlists.selectedRows().length === 0) return 'Select at least one song.'
		if (this.noLibraryFolder()) return 'Choose a library folder in Settings first.'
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

	/** Filled stars (0..5) for the share of the game's songs already in the library. */
	stars(game: SetlistGame) {
		return Math.round(this.ownedShare(game) * 5)
	}

	gemClass(row: ReviewRow) {
		switch (row.status) {
			case 'matched': return 'gem-hit'
			case 'fallback': return 'gem-half'
			case 'owned': return 'gem-owned'
			case 'error': return 'gem-error'
			default: return 'gem-miss'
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

	/** The last review row ticked or unticked: one end of a Shift-click range. */
	private rowAnchor: string | null = null

	/** A tick box click. With Shift held, every tickable row from the last one clicked to this one takes this row's new state. */
	onRowCheck(row: ReviewRow, event: MouseEvent) {
		const on = (event.target as HTMLInputElement).checked
		const keys = event.shiftKey ? rangeKeys(this.tickableRowKeys(), this.rowAnchor, row.key) : [row.key]
		this.setlists.setRowsSelected(keys, on)
		this.rowAnchor = row.key
		// Shift-click also selects the page text between the clicks: drop it.
		if (event.shiftKey) window.getSelection()?.removeAllRanges()
	}

	/** Rows that show a tick box, in the order the review lists them. */
	private tickableRowKeys(): string[] {
		return this.reviewItems().flatMap(item => {
			if (item.kind !== 'row') return []
			const row = item.row
			const tickable = this.setlists.canSelect(row) && row.status !== 'owned' && this.setlists.rowDownload(row)?.type !== 'done'
			return tickable ? [row.key] : []
		})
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

	clearGameFilter() {
		this.setlists.gameQuery.set('')
		this.setlists.franchise.set('all')
	}

	showAllSongs() {
		this.setlists.statusFilter.set('all')
		this.setlists.songQuery.set('')
	}
}
