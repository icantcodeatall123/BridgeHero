/** Setlist mode: whole Guitar Hero / Rock Band setlists resolved against Chorus Encore. Mirrors src-tauri/src/setlists. */

export type Franchise = 'Guitar Hero' | 'Rock Band'
export type SetlistPart = 'disc' | 'dlc'
export type MatchTier = 'official' | 'otherOfficial' | 'custom'
export type ResolveStatus = 'matched' | 'fallback' | 'missing' | 'owned' | 'error'

export interface SetlistGame {
	id: string
	name: string
	folder: string
	franchise: Franchise
	year: number
	developers: string[]
	icon: string
	discIcons: string[]
	dlcIcons: string[]
	dlcFrom?: { file: string; era: string } | null
	discCount: number
	dlcCount: number
	downloadedCount: number
}

export interface SetlistGamesResponse {
	games: SetlistGame[]
	dataVersion: number
	dataSource: string
}

export interface SetlistSong {
	artist: string
	title: string
	year?: number | null
	section?: string | null
	bonus?: boolean | null
	pack?: string | null
	released?: string | null
	era?: string | null
}

export interface SetlistSongsResponse {
	disc: SetlistSong[]
	dlc: SetlistSong[]
	sources: string[]
}

/** A chart as returned by the Chorus Encore API (the fields Bridge Hero reads). */
export interface EncoreChart {
	md5: string
	name?: string | null
	artist?: string | null
	album?: string | null
	genre?: string | null
	year?: string | null
	charter?: string | null
	chartId?: number | null
	songId?: number | null
	icon?: string | null
	hasVideoBackground: boolean
	album_track?: number | null
	song_length?: number | null
	modifiedTime?: string | null
	albumArtMd5?: string | null
	instruments?: string[]
	[key: string]: unknown
}

export interface MatchCandidate {
	chart: EncoreChart
	tier: MatchTier
	exactTitle: boolean
	exactArtist: boolean
	extra: string[]
	variant: string[]
	fullBand: boolean
	byDeveloper: boolean
}

export interface ResolvedSong {
	key: string
	gameId: string
	part: SetlistPart
	index: number
	artist: string
	title: string
	section: string | null
	pack: string | null
	status: ResolveStatus
	tier: MatchTier | null
	highConfidence: boolean
	chosen: MatchCandidate | null
	alternatives: MatchCandidate[]
	sizeBytes: number | null
	ownedPath: string | null
	error: string | null
	selected: boolean
}

export interface ResolveRequest {
	requestId: string
	games: { gameId: string; disc: boolean; dlc: boolean }[]
}

export interface ResolveProgress {
	requestId: string
	done: number
	total: number
	current: string
}

export interface SetlistDownloadSelection {
	gameId: string
	part: SetlistPart
	chart: EncoreChart
}

export interface SetlistDownloadResponse {
	queued: number
	skipped: number
	folder: string
}

export interface FreeSpace {
	folder: string | null
	freeBytes: number | null
}

export interface ToolInfo {
	installed: boolean
	path: string | null
	source: 'bridgeHero' | 'system' | null
	canInstall: boolean
}

export interface ToolsStatus {
	ytDlp: ToolInfo
	ffmpeg: ToolInfo
}

export interface ToolInstallProgress {
	tool: string
	message: string
	percent: number | null
}
