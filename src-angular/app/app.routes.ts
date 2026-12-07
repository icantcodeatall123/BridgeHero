import { Routes } from '@angular/router'

import { BrowseComponent } from './components/browse/browse.component'

// Browse opens first and loads with the app; the other tabs load the first time they are opened.
export const routes: Routes = [
	{ path: 'browse', component: BrowseComponent, data: { shouldReuse: true } },
	{
		path: 'setlists',
		loadComponent: () => import('./components/setlists/setlists.component').then(m => m.SetlistsComponent),
		data: { shouldReuse: true },
	},
	{
		path: 'library',
		loadComponent: () => import('./components/library/library.component').then(m => m.LibraryComponent),
		data: { shouldReuse: true },
	},
	{
		path: 'video-sync',
		loadComponent: () => import('./components/video-sync/video-sync.component').then(m => m.VideoSyncComponent),
		data: { shouldReuse: true },
	},
	{
		path: 'art-studio',
		loadComponent: () => import('./components/art-studio/art-studio.component').then(m => m.ArtStudioComponent),
		data: { shouldReuse: true },
	},
	{
		path: 'lyrics',
		loadComponent: () => import('./components/lyrics/lyrics.component').then(m => m.LyricsComponent),
		data: { shouldReuse: true },
	},
	{
		path: 'tools',
		loadComponent: () => import('./components/tools/tools.component').then(m => m.ToolsComponent),
		data: { shouldReuse: true },
	},
	{
		path: 'settings',
		loadComponent: () => import('./components/settings/settings.component').then(m => m.SettingsComponent),
		data: { shouldReuse: true },
	},
	{ path: 'about', redirectTo: '/settings' },
	{ path: '**', redirectTo: '/browse' },
]
