import { HttpClient } from '@angular/common/http'
import { Injectable, signal, computed } from '@angular/core'

import _ from 'lodash'
import { catchError, EMPTY, expand, map, mergeMap, Observable, tap, throwError, timer, toArray } from 'rxjs'
import { Difficulty, Instrument } from 'scan-chart'
import { environment } from 'src-angular/environments/environment'
import { AdvancedSearch, ChartData, SearchResult } from 'src-shared/interfaces/search.interface'
import { DrumTypeName } from 'src-shared/UtilFunctions'

/** The most songs the API sends for one request. */
const apiPageSize = 250
/** Browse loads 1,000 songs at a time: four API pages. */
const pagesPerLoad = 4

/** A page with `apiPageSize` songs means the API may have more. The API counts songs, and a song can have several charts. */
function isFullPage(data: ChartData[]) {
	return _.uniqBy(data, c => c.songId ?? -1 * c.chartId).length >= apiPageSize
}

/** One invalid field of a search the API rejected. `message` is meant to be shown to the user as the API sent it. */
export interface AdvancedSearchError {
	message: string
	path: (string | number)[]
}

function isAdvancedSearchError(value: unknown): value is AdvancedSearchError {
	return _.isPlainObject(value)
		&& typeof (value as Partial<AdvancedSearchError>).message === 'string'
		&& Array.isArray((value as Partial<AdvancedSearchError>).path)
		&& (value as AdvancedSearchError).path.every(part => typeof part === 'string' || typeof part === 'number')
}

/** @returns the invalid fields in the API's 400 response body `{ message: { message, path }[] }`, or none if `body` has another shape. */
function parseAdvancedSearchErrors(body: unknown): AdvancedSearchError[] {
	const messages = _.isPlainObject(body) ? (body as { message?: unknown }).message : undefined
	return Array.isArray(messages) ? messages.filter(isAdvancedSearchError) : []
}

@Injectable({
	providedIn: 'root',
})
export class SearchService {

	readonly searchLoading = signal(false)
	readonly songsResponse = signal<Partial<SearchResult>>({})
	readonly currentPage = signal(1)
	readonly isDefaultSearch = signal(true)
	readonly isAdvancedSearch = signal(false)
	readonly lastAdvancedSearch = signal<AdvancedSearch | null>(null)
	/** What the API rejected in the last advanced search. Empty when that search was accepted, and after any other search. */
	readonly advancedSearchErrors = signal<AdvancedSearchError[]>([])

	readonly groupedSongs = signal<ChartData[][]>([])

	readonly availableIcons = signal<string[]>([])

	// Form control signals
	readonly searchValue = signal('')
	readonly instrument = signal<Instrument | null>(
		(localStorage.getItem('instrument') === 'null' ? null : localStorage.getItem('instrument')) as Instrument | null
	)
	readonly difficulty = signal<Difficulty | null>(
		(localStorage.getItem('difficulty') === 'null' ? null : localStorage.getItem('difficulty')) as Difficulty | null
	)
	readonly drumType = signal<DrumTypeName | null>(
		(localStorage.getItem('drumType') === 'null' ? null : localStorage.getItem('drumType')) as DrumTypeName | null
	)
	readonly drumsReviewed = signal<boolean>((localStorage.getItem('drumsReviewed') ?? 'false') === 'true')

	readonly sortDirection = signal<'asc' | 'desc'>('asc')
	readonly sortColumn = signal<'name' | 'artist' | 'album' | 'genre' | 'year' | 'charter' | 'length' | 'modifiedTime' | null>(null)

	// Signal for notifying components of search events
	readonly searchEvent = signal<{ type: 'new' | 'update'; response: Partial<SearchResult> } | null>(null)

	/** Whether the last load came back full, so scrolling to the end loads another 1,000. */
	private readonly morePages = signal(false)
	readonly areMorePages = computed(() => this.morePages())

	constructor(private http: HttpClient) {
		this.http.get<{ "name": string; "sha1": string }[]>('https://sources.clonehero.net/icons.json').subscribe(result => {
			this.availableIcons.set(result.map(r => r.name))
		})

		// Perform initial search
		setTimeout(() => {
			this.search().subscribe()
		}, 0)
	}

	setInstrument(value: Instrument | null) {
		this.instrument.set(value)
		localStorage.setItem('instrument', `${value}`)
		if (this.songsResponse().page) {
			this.search(this.searchValue() || '*').subscribe()
		}
	}

	setDifficulty(value: Difficulty | null) {
		this.difficulty.set(value)
		localStorage.setItem('difficulty', `${value}`)
		if (this.songsResponse().page) {
			this.search(this.searchValue() || '*').subscribe()
		}
	}

	setDrumType(value: DrumTypeName | null) {
		this.drumType.set(value)
		localStorage.setItem('drumType', `${value}`)
		if (this.songsResponse().page) {
			this.search(this.searchValue() || '*').subscribe()
		}
	}

	setDrumsReviewed(value: boolean) {
		this.drumsReviewed.set(value)
		localStorage.setItem('drumsReviewed', `${value}`)
		if (this.songsResponse()?.page) {
			this.search(this.searchValue() || '*').subscribe()
		}
	}

	/**
	 * General search, uses the `/search?q=` endpoint.
	 *
	 * If fetching the next page, set `nextPage=true` to incremement the page count in the search.
	 *
	 * Leave the search term blank to fetch the songs with charts most recently added.
	 */
	public search(search = '*', nextPage = false) {
		this.searchLoading.set(true)
		this.isDefaultSearch.set(search === '*')
		this.isAdvancedSearch.set(false)
		this.advancedSearchErrors.set([])

		if (nextPage) {
			this.currentPage.update(p => p + 1)
		} else {
			this.currentPage.set(1)
		}

		const body = {
			search,
			per_page: apiPageSize,
			instrument: this.instrument(),
			difficulty: this.difficulty(),
			drumType: this.drumType(),
			drumsReviewed: this.drumsReviewed(),
			sort: this.sortColumn() !== null ? { type: this.sortColumn(), direction: this.sortDirection() } : null,
			source: 'bridge',
		}
		return this.loadPages(this.currentPage(), page => this.postWithRetry<SearchResult>('/search', { ...body, page })).pipe(
			catchError(err => {
				this.searchLoading.set(false)
				console.log(err)
				return throwError(() => err)
			}),
			tap(response => {
				this.searchLoading.set(false)

				if (!nextPage) {
					// Don't reload results if they are the same
					if (this.groupedSongs().length > 0 && hasSameResults(this.songsResponse(), response)) {
						return
					} else {
						this.groupedSongs.set([])
					}
				}
				this.songsResponse.set(response)

				const newGroups = _.chain(response.data)
					.groupBy(c => c.songId ?? -1 * c.chartId)
					.values()
					.value()

				this.groupedSongs.update(songs => [...songs, ...newGroups])

				this.searchEvent.set({
					type: nextPage ? 'update' : 'new',
					response,
				})
			})
		)
	}

	public advancedSearch(search: AdvancedSearch, nextPage = false) {
		this.searchLoading.set(true)
		this.isDefaultSearch.set(false)
		this.isAdvancedSearch.set(true)
		this.lastAdvancedSearch.set(search)
		this.advancedSearchErrors.set([])

		if (nextPage) {
			this.currentPage.update(p => p + 1)
		} else {
			this.currentPage.set(1)
		}

		return this.loadPages(this.currentPage(), page =>
			this.postWithRetry<{ data: SearchResult['data']; found: number }>('/search/advanced', { per_page: apiPageSize, page, ...search })
		).pipe(
			catchError(err => {
				this.searchLoading.set(false)
				console.log(err)
				if (err.status === 400) {
					this.showRejectedAdvancedSearch(err.error)
				}
				return throwError(() => err)
			}),
			tap(response => {
				this.searchLoading.set(false)

				if (!nextPage) {
					// Don't reload results if they are the same
					if (this.groupedSongs().length > 0 && hasSameResults(this.songsResponse(), response)) {
						return
					} else {
						this.groupedSongs.set([])
					}
				}

				this.songsResponse.set(response)

				const newGroups = _.chain(response.data)
					.groupBy(c => c.songId ?? -1 * c.chartId)
					.values()
					.value()

				this.groupedSongs.update(songs => [...songs, ...newGroups])

				this.searchEvent.set({
					type: nextPage ? 'update' : 'new',
					response,
				})
			})
		)
	}

	/** POSTs to the API, retrying network and server errors every 2 seconds, up to 10 times. A 400 (rejected search) fails at once. */
	private postWithRetry<T>(path: string, body: object): Observable<T> {
		let retries = 10
		return this.http.post<T>(`${environment.apiUrl}${path}`, body).pipe(
			catchError((err, caught) => {
				if (err.status === 400 || retries-- <= 0) {
					return throwError(() => err)
				}
				return timer(2000).pipe(mergeMap(() => caught))
			})
		)
	}

	/**
	 * One Browse load of up to `songsPerLoad` songs. The API sends at most 250 songs a request, so a load asks for its
	 * API pages one after another, stopping early at a short page (the end of the results), and joins them.
	 */
	private loadPages<T extends { data: ChartData[] }>(load: number, post: (apiPage: number) => Observable<T>) {
		const firstPage = (load - 1) * pagesPerLoad + 1
		return post(firstPage).pipe(
			expand((response, i) => (isFullPage(response.data) && i + 1 < pagesPerLoad ? post(firstPage + i + 1) : EMPTY)),
			toArray(),
			map(responses => {
				this.morePages.set(responses.length === pagesPerLoad && isFullPage(responses[responses.length - 1].data))
				return { ...responses[0], page: load, data: responses.flatMap(r => r.data) }
			})
		)
	}

	/** Shows why the API rejected an advanced search, and clears the results of the search before it, which no longer match the form. */
	private showRejectedAdvancedSearch(body: unknown) {
		this.advancedSearchErrors.set(parseAdvancedSearchErrors(body))
		this.morePages.set(false)
		const response = { found: 0, data: [] }
		this.groupedSongs.set([])
		this.songsResponse.set(response)
		this.searchEvent.set({ type: 'new', response })
	}

	public getNextSearchPage() {
		if (this.areMorePages() && !this.searchLoading()) {
			if (this.isAdvancedSearch()) {
				this.advancedSearch(this.lastAdvancedSearch()!, true).subscribe()
			} else {
				this.search(this.searchValue() || '*', true).subscribe()
			}
		}
	}

	public reloadSearch() {
		if (this.isAdvancedSearch()) {
			const lastSearch = this.lastAdvancedSearch()!
			lastSearch.sort = this.sortColumn() !== null ? { type: this.sortColumn()!, direction: this.sortDirection() } : null
			this.lastAdvancedSearch.set(lastSearch)
			this.advancedSearch(lastSearch, false).subscribe()
		} else {
			this.search(this.searchValue() || '*', false).subscribe()
		}
	}
}

/**
 * @returns true if `next` has the same charts in the same order, and the same `found` count, as `current`.
 * Changing only the sort returns the same charts in a new order, so the order counts.
 */
function hasSameResults(current: Partial<SearchResult>, next: Pick<SearchResult, 'data' | 'found'>) {
	return current.found === next.found
		&& _.isEqual(current.data?.map(chart => chart.chartId), next.data.map(chart => chart.chartId))
}
