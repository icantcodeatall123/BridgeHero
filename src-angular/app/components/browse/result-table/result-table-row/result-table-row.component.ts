import { Component, input, output, OnInit, inject, computed, effect, signal } from '@angular/core'
import { DatePipe } from '@angular/common'

import { SearchService } from 'src-angular/app/core/services/search.service.js'
import { SettingsService } from 'src-angular/app/core/services/settings.service.js'

import { ChartData } from '../../../../../../src-shared/interfaces/search.interface.js'
import { msToRoughTime } from '../../../../../../src-shared/UtilFunctions.js'
import { SelectionService } from '../../../../core/services/selection.service.js'

@Component({
	selector: 'tr[app-result-table-row]',
	standalone: true,
	imports: [DatePipe],
	templateUrl: './result-table-row.component.html',
	styles: `
		/* The cells hold text of different sizes (the title is bigger than the artist beside it): they sit on the row's
		   one baseline instead of each being centred by its own height. The tick box cell has no text and stays centred. */
		td { vertical-align: baseline; }
		td:first-child { vertical-align: middle; }

		/* Song title in the shared .song-title face, artist a step down, the rest muted: the song list's reading order. */
		.cell-artist { color: color-mix(in oklab, var(--color-base-content) 84%, transparent); }

		/* Several charts of one song: a small plate after the title. */
		.count-chip {
			flex-shrink: 0;
			padding: 0.1rem 0.4rem 0.05rem;
			border-radius: 0.25rem;
			background: var(--plate-hi);
			box-shadow: inset 0 0 0 1px var(--hairline), inset 0 1px 0 var(--trim-hi);
			font-family: var(--font-menu);
			font-size: 0.6875rem;
			font-weight: 700;
			line-height: 1.2;
			text-transform: uppercase;
			letter-spacing: 0.06em;
			color: color-mix(in oklab, var(--color-base-content) 70%, transparent);
			font-variant-numeric: tabular-nums;
		}
	`,
})
export class ResultTableRowComponent implements OnInit {
	private selectionService = inject(SelectionService)
	private searchService = inject(SearchService)
	private settingsService = inject(SettingsService)

	song = input.required<ChartData[]>()
	isInLibrary = input(false)

	rowFocused = output<void>()
	/** The tick box was clicked: its new state, and whether Shift was held (the table ticks the range). */
	checkClicked = output<{ on: boolean; shift: boolean }>()

	groupId = computed(() => this.song()[0].groupId)

	songLength = computed(() => msToRoughTime(this.song()[0].notesData.effectiveLength))

	songDifficulty = computed(() => {
		const instrument = this.searchService.instrument()
		const chart = this.song()[0]
		switch (instrument) {
			case 'guitar': return chart.diff_guitar ?? '?'
			case 'guitarcoop': return chart.diff_guitar_coop ?? '?'
			case 'rhythm': return chart.diff_rhythm ?? '?'
			case 'bass': return chart.diff_bass ?? '?'
			case 'drums': return chart.diff_drums ?? '?'
			case 'keys': return chart.diff_keys ?? '?'
			case 'guitarghl': return chart.diff_guitarghl ?? '?'
			case 'guitarcoopghl': return chart.diff_guitar_coop_ghl ?? '?'
			case 'rhythmghl': return chart.diff_rhythm_ghl ?? '?'
			case 'bassghl': return chart.diff_bassghl ?? '?'
			default: return ''
		}
	})

	uploaded = computed(() => this.song()[0].modifiedTime)

	selected = computed(() => this.selectionService.getSelection(this.groupId()))

	ngOnInit() {
		this.selectionService.setSelection(this.groupId(), this.selectionService.isAllSelected())
	}

	hasColumn(column: string) {
		return this.settingsService.visibleColumns.includes(column)
	}

	onCheckClick(event: MouseEvent) {
		event.stopPropagation()
		this.checkClicked.emit({ on: (event.target as HTMLInputElement).checked, shift: event.shiftKey })
	}
}
