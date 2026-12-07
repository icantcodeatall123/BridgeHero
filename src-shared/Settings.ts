import { Difficulty, Instrument } from 'scan-chart'

import { ThemeColors } from './interfaces/theme.interface'

export const themes = [
	'headliner',
	'soundcheck',
	'business',
	'dark',
	'dim',
	'night',
	'sunset',
	'synthwave',
	'aqua',
	'emerald',
	'lemonade',
	'nord',
	'valentine',
	'winter',
	'aren',
	'froogs',
] as const

/**
 * Represents a library folder entry.
 */
export interface LibraryFolder {
	path: string       // The path to the library folder
	isDefault: boolean // Whether this is the default folder for downloads
}

/**
 * Represents Bridge Hero's user settings (mirrored by src-tauri/src/settings.rs).
 */
export interface Settings {
	downloadVideos: boolean                   // If background videos should be downloaded
	theme: typeof themes[number]              // The name of the currently enabled UI theme
	customTheme: ThemeColors | null           // The colors of a custom theme
	customThemePath: string | null            // The last folder that contained the `customTheme`'s file
	libraryPath: string | undefined           // DEPRECATED: Kept for migration, use libraryFolders instead
	libraryFolders: LibraryFolder[]           // List of library folders, one should be marked as default
	issueScanPath: string | undefined         // The path to use when scanning for issues
	spreadsheetOutputPath: string | undefined // The path to use when saving generated issues
	chartFolderName: string                   // The relative path and name of the chart that is saved in the default library folder
	isSng: boolean                            // If the chart should be downloaded as a .sng file or as a chart folder
	isCompactTable: boolean                   // If the search result table should have reduced padding
	visibleColumns: string[]                  // The search result columns to include
	zoomFactor: number                        // How much the display should be zoomed
	instrument: Instrument | null             // The instrument selected by default, or `null` for "Any Instrument"
	difficulty: Difficulty | null             // The difficulty selected by default, or `null` for "Any Difficulty"
	volume: number                            // The volume of the chart preview (0-100)
	downloadConcurrency: number               // How many charts download at the same time (1-4)
	setlistFolder?: string                    // Where setlist downloads go; unset = the default library folder
	setlistDlcSubfolder: boolean              // Put each game's DLC in a "DLC" subfolder of the game folder
	setlistPreferFullBand: boolean            // Prefer community "Full Band" upgrades of official rips
	setlistAllowOtherOfficial: boolean        // Allow the same song from another official game when the game's own rip is missing
	setlistAllowCustom: boolean               // Allow a community chart when no official chart exists
	setlistSkipOwnedSongs: boolean            // Skip songs already in the library from a different chart
}

/**
 * Bridge Hero's default user settings.
 */
export const defaultSettings: Settings = {
	downloadVideos: true,
	theme: 'headliner',
	customTheme: null,
	customThemePath: null,
	libraryPath: undefined,
	libraryFolders: [],
	issueScanPath: undefined,
	spreadsheetOutputPath: undefined,
	chartFolderName: '{artist} - {name} ({charter})',
	isSng: false,
	isCompactTable: false,
	visibleColumns: ['artist', 'album', 'genre', 'year'],
	zoomFactor: 1,
	instrument: 'guitar',
	difficulty: null,
	volume: 50,
	downloadConcurrency: 2,
	setlistDlcSubfolder: true,
	setlistPreferFullBand: false,
	setlistAllowOtherOfficial: true,
	setlistAllowCustom: true,
	setlistSkipOwnedSongs: true,
}
