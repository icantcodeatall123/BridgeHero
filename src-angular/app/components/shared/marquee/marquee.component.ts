import { ChangeDetectionStrategy, Component, computed, input } from '@angular/core'

const BULBS = 56

/**
 * The marquee letterboard: the one lit headline strip of a screen. Letters drop into their slots when the title
 * changes; the bulb row under the plate shows progress (0..1), chases while the total is unknown (`null`), and is
 * absent when `progress` is undefined. Right-side figures are projected content (use `.marquee-figure`).
 */
@Component({
	selector: 'app-marquee',
	standalone: true,
	changeDetection: ChangeDetectionStrategy.OnPush,
	template: `
		<div class="marquee" [class.marquee-compact]="size() === 'sm'">
			<h1 class="marquee-letters min-w-0" [class]="'marquee-' + size()" [class.marquee-red]="red()" [attr.aria-label]="title()">
				@for (letter of letters(); track letter.key) {
					<span class="marquee-letter" aria-hidden="true" [style.--i]="letter.index">{{ letter.char }}</span>
				}
			</h1>
			<ng-content />
		</div>
		@if (progress() === undefined) {
			<!-- Idle sockets belong to the headline plates; the compact status strip shows bulbs only while working. -->
			@if (size() !== 'sm') {
			<div class="marquee-bulbs" aria-hidden="true">
				@for (bulb of bulbs(); track bulb.index) {
					<span class="marquee-bulb"></span>
				}
			</div>
			}
		} @else {
			<div
				class="marquee-bulbs"
				[class.chase]="progress() === null"
				role="progressbar"
				[attr.aria-label]="progressLabel()"
				[attr.aria-valuemin]="0"
				[attr.aria-valuemax]="100"
				[attr.aria-valuenow]="progress() === null ? null : percent()">
				@for (bulb of bulbs(); track bulb.index) {
					<span class="marquee-bulb" [class.lit]="bulb.lit" [class.err]="bulb.err" [style.--d]="bulb.delay"></span>
				}
			</div>
		}
	`,
})
export class MarqueeComponent {
	title = input.required<string>()
	size = input<'lg' | 'md' | 'sm'>('lg')
	red = input(false)
	/** 0..1, `null` for an unknown total (chase), `undefined` when idle (the sockets rest unlit). */
	progress = input<number | null | undefined>(undefined)
	/** Share of the lit bulbs (0..1) to draw in the error colour, counted from the end of the lit run. */
	errorShare = input(0)
	progressLabel = input('Progress')

	letters = computed(() => {
		const title = this.title()
		// Spaces stay as spaces; the key changes with the title so every letter drops in again.
		return [...title].map((char, index) => ({ char: char === ' ' ? ' ' : char, index, key: `${title}\u0000${index}` }))
	})

	percent = computed(() => Math.round((this.progress() ?? 0) * 100))

	bulbs = computed(() => {
		const progress = this.progress()
		const lit = progress === null || progress === undefined ? 0 : Math.round(Math.min(1, Math.max(0, progress)) * BULBS)
		const errors = Math.round(lit * Math.min(1, Math.max(0, this.errorShare())))
		return Array.from({ length: BULBS }, (_, index) => ({
			index,
			lit: index < lit - errors,
			err: index >= lit - errors && index < lit,
			delay: `${(index % 3) * 300 - 900}ms`,
		}))
	})
}
