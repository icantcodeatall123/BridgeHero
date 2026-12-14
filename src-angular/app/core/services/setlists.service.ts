import { computed, effect, inject, Injectable, signal, untracked } from '@angular/core'

import { DownloadProgress } from '../../../../src-shared/interfaces/download.interface'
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

/** One game's parts waiting for (or in) a lookup. */
export interface LookupRequest {
	gameId: string
	disc: boolean
	dlc: boolean
}

/** A resolved song plus the player's edits on the review screen. */
export interface ReviewRow extends ResolvedSong {
	/** md5 of the chart the player picked (defaults to the matcher's choice). */
	pickMd5: string | null
}

interface DownloadBatch {
	md5s: Set<string>
	response: SetlistDownloadResponse
}

/** What is saved to disk so the queue survives restarts and updates. */
interface SavedQueue {
	version: 1
	view: 'picker' | 'review'
	rows: ReviewRow[]
	batch: { md5s: string[]; response: SetlistDownloadResponse } | null
}

const partKey = (gameId: string, part: SetlistPart) => `${gameId}:${part}`

/**
 * Setlist mode state: which games are picked, the lookup queue, the review table, and the download batches.
 * Lives in a root service so it survives tab switches, and is saved to disk so it survives restarts and updates.
 *
 * The review is a queue that only grows: "Find charts" adds the picked games to it (looked up one request at a
 * time, in the background), and the player can minimize it, pick more games and add those too while earlier songs
 * download.
 */
@Injectable({ providedIn: 'root' })
export class SetlistsService {
	private downloadService = inject(DownloadService)

	readonly games = signal<SetlistGame[]>([])
	readonly loadError = signal<string | null>(null)
	readonly franchise = signal<FranchiseFilter>('all')
	readonly gameQuery = signal('')
	readonly picks = signal<Map<string, GamePick>>(new Map())

	/** Which screen the tab shows: the game picker, or the review queue. */
	readonly view = signal<'picker' | 'review'>('picker')
	/** Progress of the lookup that is running, null when none is. */
	readonly resolving = signal<ResolveProgress | null>(null)
	/** Games waiting for the running lookup to finish. */
	readonly pendingLookups = signal<LookupRequest[]>([])
	/** Games in the running lookup. */
	readonly activeLookup = signal<LookupRequest[]>([])
	readonly resolveError = signal<string | null>(null)
	readonly rows = signal<ReviewRow[]>([])
	readonly statusFilter = signal<StatusFilter>('all')
	readonly songQuery = signal('')

	readonly freeSpace = signal<FreeSpace | null>(null)
	readonly batch = signal<DownloadBatch | null>(null)
	readonly downloadError = signal<string | null>(null)

	private resolveRequestId: string | null = null
	private lookupRunning = false
	/** The games of a lookup that failed, for "Try again". */
	private failedLookup: LookupRequest[] = []
	private seenInBatch = new Set<string>()
	private reloadedForBatch = false
	private restored = false
	private saveTimer: ReturnType<typeof setTimeout> | null = null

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

	/** Game parts already in the queue: looked up, being looked up, or waiting for a lookup. */
	readonly queuedParts = computed(() => {
		const set = new Set<string>()
		for (const row of this.rows()) set.add(partKey(row.gameId, row.part))
		for (const req of [...this.activeLookup(), ...this.pendingLookups()]) {
			if (req.disc) set.add(partKey(req.gameId, 'disc'))
			if (req.dlc) set.add(partKey(req.gameId, 'dlc'))
		}
		return set
	})

	/** Games with something in the queue, in the order they joined it. */
	readonly queuedGames = computed(() => {
		const ids: string[] = []
		for (const key of this.queuedParts()) {
			const id = key.slice(0, key.lastIndexOf(':'))
			if (!ids.includes(id)) ids.push(id)
		}
		return ids.map(id => this.gamesById().get(id)).filter((g): g is SetlistGame => !!g)
	})

	/** Anything in the queue: songs to review, a lookup running, or games waiting for one. */
	readonly hasQueue = computed(() => this.rows().length > 0 || !!this.resolving() || this.pendingLookups().length > 0 || !!this.resolveError())

	/** Songs waiting for a lookup (running or queued). */
	readonly lookupSongCount = computed(() => {
		let total = 0
		for (const req of [...this.activeLookup(), ...this.pendingLookups()]) {
			const game = this.gamesById().get(req.gameId)
			if (game) total += (req.disc ? game.discCount : 0) + (req.dlc ? game.dlcCount : 0)
		}
		return total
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

	/** The shared download queue by chart md5, for each row's download state. */
	readonly downloadsByMd5 = computed(() => new Map(this.downloadService.downloads().map(d => [d.md5, d])))

	/** Download progress of every setlist batch since the last one finished, from the shared download queue. */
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
		this.restoreQueue()

		// The stars and "in library" counts change as a batch lands: reload them once it finishes.
		effect(() => {
			const progress = this.batchProgress()
			if (progress?.finished && !this.reloadedForBatch) {
				this.reloadedForBatch = true
				untracked(() => this.loadGames())
			}
		})

		// Save the queue (debounced) whenever it changes, so a restart or an update picks up where it left off.
		effect(() => {
			const saved: SavedQueue = {
				version: 1,
				view: this.view(),
				rows: this.rows(),
				batch: this.batch() ? { md5s: [...this.batch()!.md5s], response: this.batch()!.response } : null,
			}
			if (!this.restored) return
			if (this.saveTimer) clearTimeout(this.saveTimer)
			this.saveTimer = setTimeout(() => {
				const empty = saved.rows.length === 0 && !saved.batch
				window.electron.invoke.setlistsSaveQueue(empty ? null : saved).catch(err => console.error('Failed to save the setlist queue:', err))
			}, 600)
		})
	}

	private async restoreQueue() {
		try {
			const saved = (await window.electron.invoke.setlistsLoadQueue()) as SavedQueue | null
			if (saved?.version === 1 && Array.isArray(saved.rows) && this.rows().length === 0 && !this.lookupRunning) {
				this.rows.set(saved.rows)
				if (saved.batch) this.batch.set({ md5s: new Set(saved.batch.md5s), response: saved.batch.response })
				if (saved.rows.length > 0) {
					this.view.set(saved.view)
					this.refreshFreeSpace()
				}
			}
		} catch (err) {
			console.error('Failed to load the setlist queue:', err)
		} finally {
			this.restored = true
		}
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

	isQueued(gameId: string, part: SetlistPart) {
		return this.queuedParts().has(partKey(gameId, part))
	}

	/** The parts of a game that are not in the queue yet. */
	partsLeft(game: SetlistGame): GamePick {
		return { disc: game.discCount > 0 && !this.isQueued(game.id, 'disc'), dlc: game.dlcCount > 0 && !this.isQueued(game.id, 'dlc') }
	}

	/** Every part of the game is already in the queue. */
	isFullyQueued(game: SetlistGame) {
		const left = this.partsLeft(game)
		return !left.disc && !left.dlc
	}

	toggleGame(game: SetlistGame) {
		if (!this.isPicked(game.id) && this.isFullyQueued(game)) return
		this.picks.update(picks => {
			const next = new Map(picks)
			if (next.has(game.id)) next.delete(game.id)
			else next.set(game.id, this.partsLeft(game))
			return next
		})
	}

	setPart(game: SetlistGame, part: SetlistPart, on: boolean) {
		if (on && this.isQueued(game.id, part)) return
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

	/**
	 * Adds the picked games to the queue and starts looking them up. The first lookup opens the review; later ones
	 * join the queue in the background, so the player can keep picking.
	 */
	findCharts() {
		const requests = [...this.picks()]
			.map(([gameId, pick]) => ({ gameId, disc: pick.disc && !this.isQueued(gameId, 'disc'), dlc: pick.dlc && !this.isQueued(gameId, 'dlc') }))
			.filter(r => r.disc || r.dlc)
		this.picks.set(new Map())
		if (requests.length === 0) return
		const openReview = !this.hasQueue()
		this.resolveError.set(null)
		this.pendingLookups.update(pending => [...pending, ...requests])
		if (openReview) {
			this.statusFilter.set('all')
			this.view.set('review')
		}
		void this.runLookups()
	}

	/** Looks up the waiting games, one request at a time, until none are left. */
	private async runLookups() {
		if (this.lookupRunning) return
		this.lookupRunning = true
		try {
			while (this.pendingLookups().length > 0) {
				const games = this.pendingLookups()
				this.pendingLookups.set([])
				this.activeLookup.set(games)
				const ok = await this.lookup(games)
				if (!ok) break
			}
		} finally {
			this.lookupRunning = false
			this.activeLookup.set([])
		}
	}

	/** One lookup request. New songs join the end of the queue; a song already there keeps the player's edits, unless its lookup failed. */
	private async lookup(games: LookupRequest[]): Promise<boolean> {
		const requestId = crypto.randomUUID()
		this.resolveRequestId = requestId
		this.downloadError.set(null)
		this.resolving.set({ requestId, done: 0, total: 0, current: '' })
		try {
			const songs = await window.electron.invoke.setlistsResolve({ requestId, games })
			if (this.resolveRequestId !== requestId) return false
			this.rows.update(rows => {
				const index = new Map(rows.map((r, i) => [r.key, i]))
				const next = [...rows]
				for (const song of songs) {
					const row: ReviewRow = { ...song, pickMd5: song.chosen?.chart.md5 ?? null }
					const at = index.get(song.key)
					if (at === undefined) next.push(row)
					else if (next[at].status === 'error') next[at] = row
				}
				return next
			})
			this.refreshFreeSpace()
			return true
		} catch (err) {
			if (this.resolveRequestId === requestId) {
				const text = errorText(err)
				if (text === 'Canceled') {
					this.pendingLookups.set([])
				} else {
					this.failedLookup = [...games, ...this.pendingLookups()]
					this.pendingLookups.set([])
					this.resolveError.set(text)
				}
			}
			return false
		} finally {
			if (this.resolveRequestId === requestId) {
				this.resolving.set(null)
				this.resolveRequestId = null
			}
		}
	}

	/** Tries the lookup that stopped again. */
	retryLookup() {
		const games = this.failedLookup
		this.failedLookup = []
		this.resolveError.set(null)
		if (games.length === 0) return
		this.pendingLookups.update(pending => [...games, ...pending])
		void this.runLookups()
	}

	/** Looks up the songs that failed again; every other row, and the player's edits to it, stays. */
	retryErrors() {
		const parts = new Map<string, LookupRequest>()
		for (const row of this.rows()) {
			if (row.status !== 'error') continue
			const req = parts.get(row.gameId) ?? { gameId: row.gameId, disc: false, dlc: false }
			req[row.part] = true
			parts.set(row.gameId, req)
		}
		if (parts.size === 0) return
		this.pendingLookups.update(pending => [...pending, ...parts.values()])
		void this.runLookups()
	}

	/** Stops the running lookup and drops the games waiting for one. */
	cancelResolve() {
		this.pendingLookups.set([])
		if (this.resolveRequestId) {
			window.electron.invoke.setlistsCancel(this.resolveRequestId)
		}
	}

	/** Back to the game picker, keeping the queue (lookups and downloads carry on). */
	minimize() {
		this.view.set('picker')
	}

	openQueue() {
		this.view.set('review')
	}

	/** Drops one game's part from the queue. Charts already sent to the download queue keep downloading. */
	removeGroup(gameId: string, part: SetlistPart) {
		this.rows.update(rows => rows.filter(r => r.gameId !== gameId || r.part !== part))
		if (!this.hasQueue()) this.view.set('picker')
	}

	/** Empties the review queue and goes back to the picker. Downloads already started carry on. */
	clearQueue() {
		this.cancelResolve()
		this.failedLookup = []
		this.rows.set([])
		this.resolveError.set(null)
		this.statusFilter.set('all')
		this.songQuery.set('')
		this.view.set('picker')
	}

	candidates(row: ReviewRow): MatchCandidate[] {
		return row.chosen ? [row.chosen, ...row.alternatives] : row.alternatives
	}

	pickedCandidate(row: ReviewRow): MatchCandidate | null {
		if (!row.pickMd5) return null
		return this.candidates(row).find(c => c.chart.md5 === row.pickMd5) ?? null
	}

	/** Where the row's chart is in the download queue, if it was sent there. */
	rowDownload(row: ReviewRow): DownloadProgress | undefined {
		return row.pickMd5 ? this.downloadsByMd5().get(row.pickMd5) : undefined
	}

	rowSize(row: ReviewRow) {
		// Sizes are only known for the matcher's choice.
		return row.pickMd5 && row.pickMd5 === row.chosen?.chart.md5 ? (row.sizeBytes ?? 0) : 0
	}

	setRowSelected(key: string, selected: boolean) {
		this.rows.update(rows => rows.map(r => (r.key === key ? { ...r, selected } : r)))
	}

	setRowsSelected(keys: readonly string[], selected: boolean) {
		const set = new Set(keys)
		this.rows.update(rows => rows.map(r => (set.has(r.key) ? { ...r, selected } : r)))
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
			const md5s = selections.map(s => s.chart.md5)
			const current = this.batch()
			const progress = this.batchProgress()
			if (current && progress && !progress.finished) {
				// Still downloading: the new charts join the running batch, so one progress bar covers them all.
				this.batch.set({
					md5s: new Set([...current.md5s, ...md5s]),
					response: { queued: current.response.queued + response.queued, skipped: current.response.skipped + response.skipped, folder: response.folder },
				})
			} else {
				this.seenInBatch = new Set()
				this.batch.set({ md5s: new Set(md5s), response })
			}
			this.reloadedForBatch = false
			// Downloaded rows leave the selection so a second press doesn't queue them again.
			const queued = new Set(md5s)
			this.rows.update(all => all.map(r => (r.pickMd5 && queued.has(r.pickMd5) ? { ...r, selected: false } : r)))
			this.loadGames()
		} catch (err) {
			this.downloadError.set(errorText(err))
		}
	}

	async cancelDownloads() {
		await window.electron.invoke.setlistsCancelDownloads(null)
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
