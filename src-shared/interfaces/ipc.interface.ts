
import { Settings } from '../Settings.js'
import { CatalogFilter, CatalogStats, ChartRecord, DuplicatesSummary, ScanProgress, ScanResult } from './catalog.interface.js'
import { VideoDownloadOptions, VideoDownloadProgress, YouTubeSearchResult } from './video-sync.interface.js'
import { AlbumArtResult, ArtDownloadOptions, ArtDownloadProgress, BackgroundGenerateOptions, ChartArtMatch } from './art-studio.interface.js'
import { LyricsSearchResult, ChartLyricsMatch, LyricsDownloadProgress } from './lyrics.interface.js'
import { Download, DownloadProgress } from './download.interface.js'
import {
	FreeSpace, ResolvedSong, ResolveProgress, ResolveRequest, SetlistDownloadResponse, SetlistDownloadSelection,
	SetlistGamesResponse, SetlistSongsResponse, ToolInstallProgress, ToolsStatus,
} from './setlists.interface.js'
import { ThemeColors } from './theme.interface.js'
import { UpdateProgress } from './update.interface.js'

/** The subset of Electron's OpenDialogOptions the backend supports. */
export interface OpenDialogOptions {
	title?: string
	defaultPath?: string
	properties?: Array<'openFile' | 'openDirectory' | 'multiSelections' | 'createDirectory' | 'showHiddenFiles'>
	filters?: Array<{ name: string; extensions: string[] }>
}

export interface OpenDialogReturnValue {
	canceled: boolean
	filePaths: string[]
}

export interface UpdateInfo {
	version: string
	releaseDate?: string | null
	releaseNotes?: string | null
}

export type Platform = 'win32' | 'darwin' | 'linux'

export interface ContextBridgeApi {
	invoke: IpcInvokeHandlers
	emit: IpcToMainEmitHandlers
	on: IpcFromMainEmitHandlers
}

/**
 * The list of possible async IPC events that return values.
 */
export interface IpcInvokeEvents {
	getSettings: {
		input: void
		output: Settings
	}
	getCurrentVersion: {
		input: void
		output: string
	}
	getPlatform: {
		input: void
		output: Platform
	}
	/** yes = found and downloading, ready = downloaded (installs when the app restarts). */
	getUpdateAvailable: {
		input: void
		output: 'yes' | 'no' | 'error' | 'ready'
	}
	getUpdateVersion: {
		input: void
		output: string | null
	}
	isMaximized: {
		input: void
		output: boolean
	}
	showOpenDialog: {
		input: OpenDialogOptions
		output: OpenDialogReturnValue
	}
	getThemeColors: {
		input: string
		output: ThemeColors | null
	}
	// Catalog Manager
	catalogScan: {
		input: string[]  // Array of library folder paths to scan
		output: ScanResult
	}
	catalogCancelScan: {
		input: void
		output: void
	}
	catalogGetCharts: {
		input: CatalogFilter
		output: ChartRecord[]
	}
	catalogGetChart: {
		input: number
		output: ChartRecord | null
	}
	catalogGetStats: {
		input: void
		output: CatalogStats
	}
	catalogGetChartsCount: {
		input: CatalogFilter
		output: number
	}
	catalogUpdateChart: {
		input: { id: number; updates: Partial<ChartRecord> }
		output: ChartRecord | null
	}
	catalogGetDistinct: {
		input: 'artist' | 'charter' | 'genre' | 'album'
		output: string[]
	}
	catalogCheckChartsExist: {
		input: Array<{ artist: string; name: string; charter: string }>
		output: Record<string, boolean>
	}
	// Video Sync
	videoSearchYouTube: {
		input: string
		output: YouTubeSearchResult[]
	}
	videoSearch: {
		input: [string, string]  // [query, source]
		output: YouTubeSearchResult[]
	}
	videoGetInfo: {
		input: string
		output: YouTubeSearchResult | null
	}
	videoDownload: {
		input: VideoDownloadOptions
		output: string
	}
	videoDownloadFromUrl: {
		input: { chartId: number; url: string; outputPath: string }
		output: string
	}
	videoSelectLocalFile: {
		input: void
		output: string | null
	}
	videoImportLocal: {
		input: { chartId: number; sourcePath: string; outputPath: string }
		output: string
	}
	videoCancelDownload: {
		input: string
		output: boolean
	}
	videoCheckTools: {
		input: void
		output: { ytDlp: boolean; ffmpeg: boolean }
	}
	videoGetChartsMissingVideo: {
		input: number
		output: Array<{
			id: number
			name: string
			artist: string
			path: string
			songLength: number | null
			suggestedQuery: string
		}>
	}
	videoBuildSearchQuery: {
		input: number
		output: string
	}
	// Art Studio
	artSearchAlbumArt: {
		input: { artist: string; album: string }
		output: AlbumArtResult[]
	}
	artDownloadImage: {
		input: ArtDownloadOptions
		output: string
	}
	artGenerateBackground: {
		input: BackgroundGenerateOptions
		output: string
	}
	artGetChartsMissingAlbumArt: {
		input: number
		output: ChartArtMatch[]
	}
	artGetChartsMissingBackground: {
		input: number
		output: ChartArtMatch[]
	}
	artCheckChartAssets: {
		input: number
		output: { hasAlbumArt: boolean; hasBackground: boolean; albumArtPath?: string; backgroundPath?: string }
	}
	artBatchFetchAlbumArt: {
		input: number[]
		output: { success: number; failed: number; skipped: number }
	}
	artBatchGenerateBackgrounds: {
		input: number[]
		output: { success: number; failed: number; skipped: number }
	}
	artDeleteBackground: {
		input: number
		output: { success: boolean; error?: string }
	}
	artDeleteAlbumArt: {
		input: number
		output: { success: boolean; error?: string }
	}
	artGetAlbumArtDataUrl: {
		input: { chartPath: string; maxSize?: number }
		output: string | null
	}
	artGetBackgroundDataUrl: {
		input: { chartPath: string; maxSize?: number }
		output: string | null
	}
	artBatchDeleteBackgrounds: {
		input: number[]
		output: { success: number; failed: number }
	}
	artBatchRegenerateBackgrounds: {
		input: { chartIds: number[]; blurAmount: number }
		output: { success: number; failed: number; skipped: number }
	}
	// Video batch and delete
	videoBatchDownload: {
		input: number[]
		output: { success: number; failed: number; skipped: number; errors: Array<{ chartId: number; error: string }> }
	}
	videoDeleteFromChart: {
		input: number
		output: { success: boolean; error?: string }
	}
	// Catalog Chart Deletion
	catalogDeleteChart: {
		input: number
		output: { success: boolean; error?: string }
	}
	catalogDeleteCharts: {
		input: number[]
		output: { success: number; failed: number; errors: string[] }
	}
	/** Duplicated songs across the whole library, and the copies that erasing them would remove. */
	catalogFindDuplicates: {
		input: void
		output: DuplicatesSummary
	}
	/** Moves every extra copy of a duplicated song to the Recycle Bin, keeping the most complete copy. */
	catalogEraseDuplicates: {
		input: void
		output: { success: number; failed: number; errors: string[] }
	}
	// Lyrics
	lyricsSearch: {
		input: { artist: string; title: string }
		output: LyricsSearchResult[]
	}
	lyricsGet: {
		input: { artist: string; title: string; album?: string; duration?: number }
		output: LyricsSearchResult | null
	}
	lyricsGetById: {
		input: number
		output: LyricsSearchResult | null
	}
	lyricsDownload: {
		input: { chartId: number; lyricsId: number; outputPath: string; chartType: 'mid' | 'chart' | 'sng' | null; offsetMs?: number }
		output: { success: boolean; error?: string }
	}
	lyricsGetChartsMissing: {
		input: number
		output: ChartLyricsMatch[]
	}
	lyricsBatchDownload: {
		input: number[]
		output: { success: number; failed: number; skipped: number }
	}
	lyricsCheckChart: {
		input: number
		output: { hasLyrics: boolean }
	}
	lyricsDelete: {
		input: number
		output: { success: boolean; error?: string }
	}
	lyricsGetAudioPath: {
		input: string
		output: { dataUrl: string; vocalStartMs: number | null; hasVocalsTrack: boolean } | null
	}
	// Setlists
	setlistsGetGames: {
		input: void
		output: SetlistGamesResponse
	}
	setlistsGetSongs: {
		input: string
		output: SetlistSongsResponse
	}
	setlistsResolve: {
		input: ResolveRequest
		output: ResolvedSong[]
	}
	setlistsCancel: {
		input: string
		output: void
	}
	setlistsDownload: {
		input: SetlistDownloadSelection[]
		output: SetlistDownloadResponse
	}
	setlistsCancelDownloads: {
		input: string[] | null
		output: number
	}
	setlistsFreeSpace: {
		input: void
		output: FreeSpace
	}
	/** Saves the Setlists review queue so it survives restarts and updates (null deletes it). */
	setlistsSaveQueue: {
		input: unknown
		output: void
	}
	setlistsLoadQueue: {
		input: void
		output: unknown
	}
	// External tools (yt-dlp, ffmpeg)
	toolsStatus: {
		input: void
		output: ToolsStatus
	}
	toolsInstall: {
		input: 'yt-dlp' | 'ffmpeg'
		output: string
	}
}

export type IpcInvokeHandlers = {
	[K in keyof IpcInvokeEvents]:
	(input: IpcInvokeEvents[K]['input']) => Promise<IpcInvokeEvents[K]['output']>
}

/**
 * The list of possible async IPC events sent to the main process that don't return values.
 */
export interface IpcToMainEmitEvents {
	download: Download
	setSettings: Settings
	downloadUpdate: void
	retryUpdate: void
	quitAndInstall: void
	openUrl: string
	toggleDevTools: void
	maximize: void
	minimize: void
	restore: void
	quit: void
	showFolder: string
	showFile: string
	scanIssues: void
	frontendReady: void
	// Catalog Manager
	catalogOpenFolder: number
}

export type IpcToMainEmitHandlers = {
	[K in keyof IpcToMainEmitEvents]: (input: IpcToMainEmitEvents[K]) => void
}

/**
 * The list of possible async IPC events sent from the main process that don't return values.
 */
export interface IpcFromMainEmitEvents {
	errorLog: string
	updateError: string
	updateAvailable: UpdateInfo | null
	updateProgress: UpdateProgress
	updateDownloaded: void
	downloadQueueUpdate: DownloadProgress
	queueUpdated: number[]
	maximized: void
	minimized: void
	updateIssueScan: { status: 'progress' | 'error' | 'done'; message: string }
	// Catalog Manager
	catalogScanProgress: ScanProgress
	// Video Sync
	videoDownloadProgress: VideoDownloadProgress
	// Art Studio
	artDownloadProgress: ArtDownloadProgress
	// Lyrics
	lyricsProgress: LyricsDownloadProgress
	// Setlists
	setlistResolveProgress: ResolveProgress
	setlistsUpdated: void
	toolInstallProgress: ToolInstallProgress
}

export type IpcFromMainEmitHandlers = {
	[K in keyof IpcFromMainEmitEvents]: (listener: (data: IpcFromMainEmitEvents[K]) => void) => void
}
