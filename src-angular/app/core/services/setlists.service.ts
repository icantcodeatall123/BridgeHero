import { computed, inject, Injectable, signal } from '@angular/core'

import {
	FreeSpace,
	MatchCandidate,
	ResolvedSong,
	ResolveProgress,
	SetlistDownloadResponse,
	SetlistGame,
	SetlistPart,
} from '../../../../src-shared/interfaces/setlists.interface'
import { DownloadService } from './download.service'

export type FranchiseFilter = 'all' | 'Guitar Hero' | 'Rock Band'
export type StatusFilter = 'all' | 'matched' | 'fallback' | 'missing' | 'owned' | 'error'

export interface GamePick {
	disc: boolean
	dlc: boolean
}

/** A resolved song plus the player's edits on the review screen. */
export interface ReviewRow extends ResolvedSong {
	/** md5 of the chart the player picked (defaults to the matcher's choice). */
	pickMd5: string | null
}

/**
 * Setlist mode state: which games are picked, the resolve run, the review table, and the download batch.
 * Lives in a root service so it survives tab switches.
 */
@Injectable({ providedIn: 'root' })
export class SetlistsService {
	private downloadService = inject(DownloadService)

	readonly games = signal<SetlistGame[]>([])
	readonly loadError = signal<string | null>(null)
	readonly franchise = signal<FranchiseFilter>('all')
	readonly gameQuery = signal('')
	readonly picks = signal<Map<string, GamePick>>(new Map())

	readonly resolving = signal<ResolveProgress | null>(null)
	readonly resolveStarted = signal(false)
	readonly resolveError = signal<string | null>(null)
	readonly rows = signal<ReviewRow[]>([])
	readonly statusFilter = signal<StatusFilter>('all')
	readonly songQuery = signal('')

	readonly freeSpace = signal<FreeSpace | null>(null)
	readonly batch = signal<{ md5s: Set<string>; response: SetlistDownloadResponse } | null>(null)
	readonly downloadError = signal<string | null>(null)

	private resolveRequestId: string | null = null
	private seenInBatch = new Set<string>()

	readonly gamesById = computed(() => new Map(this.games().map(g => [g.id, g])))
	/** Source icon -> game name, to say which official game a fallback chart came from. */
	readonly gameByIcon = computed(() => {
		const map = new Map<string, SetlistGame>()
		for (const game of this.games()) {
			for (const icon of [game.icon, ...game.discIcons, ...game.dlcIcons]) {
				if (!map.has(icon)) map.set(icon, game)
			}
		}
		return map
	})

	readonly visibleGames = computed(() => {
		const franchise = this.franchise()
		const query = this.gameQuery().trim().toLowerCase()
		return this.games().filter(
			g => (franchise === 'all' || g.franchise === franchise) && (!query || g.name.toLowerCase().includes(query) || String(g.year).includes(query)),
		)
	})

	readonly pickedGames = computed(() => [...this.picks().keys()].map(id => this.gamesById().get(id)).filter((g): g is SetlistGame => !!g))

	readonly pickedSongCount = computed(() => {
		let total = 0
		for (const [id, pick] of this.picks()) {
			const game = this.gamesById().get(id)
			if (!game) continue
			total += (pick.disc ? game.discCount : 0) + (pick.dlc ? game.dlcCount : 0)
		}
		return total
	})

	readonly totals = computed(() => {
		const games = this.games()
		return { games: games.length, songs: games.reduce((sum, g) => sum + g.discCount + g.dlcCount, 0) }
	})

	readonly counts = computed(() => {
		const counts: Record<StatusFilter, number> = { all: 0, matched: 0, fallback: 0, missing: 0, owned: 0, error: 0 }
		for (const row of this.rows()) {
			counts.all++
			counts[row.status]++
		}
		return counts
	})

	readonly visibleRows = computed(() => {
		const status = this.statusFilter()
		const query = this.songQuery().trim().toLowerCase()
		return this.rows().filter(
			r => (status === 'all' || r.status === status) && (!query || r.title.toLowerCase().includes(query) || r.artist.toLowerCase().includes(query)),
		)
	})

	readonly selectedRows = computed(() => this.rows().filter(r => r.selected && this.pickedCandidate(r)))
	readonly selectedBytes = computed(() => this.selectedRows().reduce((sum, r) => sum + this.rowSize(r), 0))

	/** Download progress of the last setlist batch, from the shared download queue. */
	readonly batchProgress = computed(() => {
		const batch = this.batch()
		if (!batch || batch.response.queued === 0) return null
		let done = 0
		let errors = 0
		let active = 0
		let percent = 0
		const seen = new Set<string>()
		for (const d of this.downloadService.downloads()) {
			if (!batch.md5s.has(d.md5) || seen.has(d.md5)) continue
			seen.add(d.md5)
			this.seenInBatch.add(d.md5)
			if (d.type === 'done') done++
			else if (d.type === 'error') errors++
			else active++
			percent += d.type === 'done' || d.type === 'error' ? 100 : (d.percent ?? 0)
		}
		// Downloads that appeared and then left the queue were cancelled: they count as finished.
		const cancelled = [...this.seenInBatch].filter(md5 => batch.md5s.has(md5) && !seen.has(md5)).length
		const total = batch.response.queued
		const fraction = Math.min(1, (percent + cancelled * 100) / (total * 100))
		return { total, done, errors, active, cancelled, fraction, finished: active === 0 && seen.size + cancelled > 0 }
	})

	constructor() {
		window.electron.on.setlistResolveProgress(progress => {
			if (progress.requestId === this.resolveRequestId) {
				this.resolving.set(progress)
			}
		})
		window.electron.on.setlistsUpdated(() => this.loadGames())
		this.loadGames()
	}

	async loadGames() {
		try {
			const response = await window.electron.invoke.setlistsGetGames()
			this.games.set(response.games)
			this.loadError.set(null)
		} catch (err) {
			this.loadError.set(errorText(err))
		}
	}

	async refreshFreeSpace() {
		try {
			this.freeSpace.set(await window.electron.invoke.setlistsFreeSpace())
		} catch {
			this.freeSpace.set(null)
		}
	}

	isPicked(id: string) {
		return this.picks().has(id)
	}

	toggleGame(game: SetlistGame) {
		this.picks.update(picks => {
			const next = new Map(picks)
			if (next.has(game.id)) next.delete(game.id)
			else next.set(game.id, { disc: game.discCount > 0, dlc: game.dlcCount > 0 })
			return next
		})
	}

	setPart(game: SetlistGame, part: SetlistPart, on: boolean) {
		this.picks.update(picks => {
			const current = picks.get(game.id)
			if (!current) return picks
			const next = new Map(picks)
			const updated = { ...current, [part]: on }
			if (!updated.disc && !updated.dlc) next.delete(game.id)
			else next.set(game.id, updated)
			return next
		})
	}

	clearPicks() {
		this.picks.set(new Map())
	}

	/** Looks the setlist up again but keeps every row that already resolved (and the player's edits to it). */
	async retryErrors() {
		const kept = new Map(this.rows().filter(r => r.status !== 'error').map(r => [r.key, r]))
		await this.resolve(kept)
	}

	async resolve(keep?: Map<string, ReviewRow>) {
		const games = [...this.picks()].map(([gameId, pick]) => ({ gameId, disc: pick.disc, dlc: pick.dlc }))
		if (games.length === 0 || this.resolving()) return
		const requestId = crypto.randomUUID()
		this.resolveRequestId = requestId
		this.resolveError.set(null)
		this.downloadError.set(null)
		this.resolveStarted.set(true)
		this.resolving.set({ requestId, done: 0, total: 0, current: '' })
		this.statusFilter.set('all')
		try {
			const songs = await window.electron.invoke.setlistsResolve({ requestId, games })
			if (this.resolveRequestId !== requestId) return
			this.rows.set(songs.map(s => keep?.get(s.key) ?? { ...s, pickMd5: s.chosen?.chart.md5 ?? null }))
			this.refreshFreeSpace()
		} catch (err) {
			if (this.resolveRequestId === requestId) {
				const text = errorText(err)
				this.resolveError.set(text === 'Canceled' ? null : text)
			}
		} finally {
			if (this.resolveRequestId === requestId) {
				this.resolving.set(null)
				this.resolveRequestId = null
			}
		}
	}

	cancelResolve() {
		if (this.resolveRequestId) {
			window.electron.invoke.setlistsCancel(this.resolveRequestId)
		}
	}

	closeReview() {
		this.rows.set([])
		this.resolveStarted.set(false)
		this.resolveError.set(null)
	}

	candidates(row: ReviewRow): MatchCandidate[] {
		return row.chosen ? [row.chosen, ...row.alternatives] : row.alternatives
	}

	pickedCandidate(row: ReviewRow): MatchCandidate | null {
		if (!row.pickMd5) return null
		return this.candidates(row).find(c => c.chart.md5 === row.pickMd5) ?? null
	}

	rowSize(row: ReviewRow) {
		// Sizes are only known for the matcher's choice.
		return row.pickMd5 && row.pickMd5 === row.chosen?.chart.md5 ? (row.sizeBytes ?? 0) : 0
	}

	setRowSelected(key: string, selected: boolean) {
		this.rows.update(rows => rows.map(r => (r.key === key ? { ...r, selected } : r)))
	}

	setVisibleSelected(selected: boolean) {
		const keys = new Set(this.visibleRows().filter(r => this.canSelect(r)).map(r => r.key))
		this.rows.update(rows => rows.map(r => (keys.has(r.key) ? { ...r, selected } : r)))
	}

	setPick(key: string, md5: string) {
		this.rows.update(rows => rows.map(r => (r.key === key ? { ...r, pickMd5: md5, selected: true } : r)))
	}

	canSelect(row: ReviewRow) {
		return row.status !== 'missing' && row.status !== 'error' && this.candidates(row).length > 0
	}

	async download() {
		const rows = this.selectedRows()
		if (rows.length === 0) return
		this.downloadError.set(null)
		const selections = rows.map(r => ({ gameId: r.gameId, part: r.part, chart: this.pickedCandidate(r)!.chart }))
		try {
			const response = await window.electron.invoke.setlistsDownload(selections)
			this.seenInBatch = new Set()
			this.batch.set({ md5s: new Set(selections.map(s => s.chart.md5)), response })
			// Downloaded rows leave the selection so a second press doesn't queue them again.
			const queued = new Set(selections.map(s => s.chart.md5))
			this.rows.update(all => all.map(r => (r.pickMd5 && queued.has(r.pickMd5) ? { ...r, selected: false } : r)))
			this.loadGames()
		} catch (err) {
			this.downloadError.set(errorText(err))
		}
	}

	async cancelDownloads() {
		const games = [...new Set(this.rows().map(r => r.gameId))]
		await window.electron.invoke.setlistsCancelDownloads(games.length ? games : null)
	}

	dismissBatch() {
		this.batch.set(null)
	}
}

export function errorText(err: unknown) {
	return err instanceof Error ? err.message : String(err)
}

export function formatBytes(bytes: number) {
	if (!bytes) return '0 MB'
	const units = ['B', 'KB', 'MB', 'GB', 'TB']
	let value = bytes
	let unit = 0
	while (value >= 1000 && unit < units.length - 1) {
		value /= 1024
		unit++
	}
	return `${value >= 100 || unit < 2 ? Math.round(value) : value.toFixed(1)} ${units[unit]}`
}
