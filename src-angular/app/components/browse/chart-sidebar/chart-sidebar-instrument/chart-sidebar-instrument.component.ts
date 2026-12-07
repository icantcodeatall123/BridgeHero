import { Component, input, computed } from '@angular/core'

import { Instrument } from 'scan-chart'
import { ChartData } from 'src-shared/interfaces/search.interface'
import { instrumentToDiff, shortInstrumentDisplay } from 'src-shared/UtilFunctions'

/** The difficulties as the letters the game lists them by. */
const difficultyLetters = [
	{ difficulty: 'easy', letter: 'E' },
	{ difficulty: 'medium', letter: 'M' },
	{ difficulty: 'hard', letter: 'H' },
	{ difficulty: 'expert', letter: 'X' },
] as const

/**
 * One instrument of the selected chart: its icon and name, the difficulties it is charted on (lit letters), and its
 * intensity (the chart's "diff" value).
 */
@Component({
	selector: 'app-chart-sidebar-instrument',
	standalone: true,
	imports: [],
	templateUrl: './chart-sidebar-instrument.component.html',
	styles: `
		:host { display: block; min-width: 0; }
		.inst-chip {
			display: flex;
			align-items: center;
			gap: 0.55rem;
			padding: 0.4rem 0.6rem 0.4rem 0.4rem;
			border-radius: var(--radius-field);
			background: color-mix(in oklab, var(--color-base-content) 4%, transparent);
			box-shadow: inset 0 0 0 1px var(--hairline), inset 0 1px 0 var(--trim-hi);
		}
		.inst-icon { width: 2rem; height: 2rem; flex-shrink: 0; }
		.diff-letters {
			display: flex;
			gap: 0.3rem;
			margin-top: 0.2rem;
			font-family: var(--font-menu);
			font-size: 0.6875rem;
			font-weight: 800;
			letter-spacing: 0.02em;
			line-height: 1;
			color: color-mix(in oklab, var(--color-base-content) 30%, transparent);
		}
		.diff-letters .is-on { color: var(--color-base-content); }
		.inst-diff { display: flex; flex-direction: column; align-items: center; flex-shrink: 0; line-height: 1; }
		.inst-diff-value {
			font-family: var(--font-menu);
			font-size: 1.25rem;
			font-weight: 800;
			font-variant-numeric: tabular-nums;
		}
		.inst-diff-label {
			margin-top: 0.1rem;
			font-family: var(--font-menu);
			font-size: 0.5625rem;
			font-weight: 700;
			text-transform: uppercase;
			letter-spacing: 0.08em;
			color: color-mix(in oklab, var(--color-base-content) 55%, transparent);
		}
	`,
})
export class ChartSidebarInstrumentComponent {

	chart = input.required<ChartData>()
	instrument = input.required<Instrument | 'vocals'>()

	label = computed(() => {
		const instrument = this.instrument()
		return instrument === 'vocals' ? 'Vocals' : shortInstrumentDisplay(instrument)
	})

	diff = computed(() => {
		const diff = this.chart()[instrumentToDiff(this.instrument())]
		return diff === null || diff < 0 ? '?' : diff
	})

	/** The difficulties this instrument is charted on. */
	private charted = computed(() => {
		const instrument = this.instrument()
		return this.chart().notesData.noteCounts
			.filter(nc => nc.instrument === instrument && nc.count > 0)
			.map(nc => nc.difficulty)
	})

	/** E, M, H and X, each lit when the instrument is charted on that difficulty. */
	difficultyFlags = computed(() => {
		const charted = this.charted()
		return difficultyLetters.map(({ difficulty, letter }) => ({ letter, charted: charted.includes(difficulty) }))
	})

	/** The charted difficulties in words, for screen readers, e.g. "easy, medium, hard and expert". */
	chartedText = computed(() => {
		const names = difficultyLetters.filter(({ difficulty }) => this.charted().includes(difficulty)).map(({ difficulty }) => difficulty)
		return names.length > 1 ? `${names.slice(0, -1).join(', ')} and ${names[names.length - 1]}` : names[0] ?? 'no difficulties'
	})
}
