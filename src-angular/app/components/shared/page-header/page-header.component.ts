import { DecimalPipe } from '@angular/common'
import { ChangeDetectionStrategy, Component, computed, input } from '@angular/core'

/**
 * The stage header: the one headline of a screen. A Metal Mania title that slams in when it changes, an optional
 * starburst sticker with the screen's headline count, figures on the right (projected content, use `.figure` with
 * `.figure-value` and `.figure-label`), and the star-power tube underneath while work runs.
 */
@Component({
	selector: 'app-page-header',
	standalone: true,
	changeDetection: ChangeDetectionStrategy.OnPush,
	host: { class: 'page-header' },
	template: `
		<div class="page-header-row">
			<h1 class="display-title min-w-0" [class.is-sm]="size() === 'sm'" [class.is-trouble]="red()">
				@for (key of titleKey(); track key) {
					<span class="display-title-slam">{{ title() }}</span>
				}
			</h1>
			@if (badge() !== null && badge() !== undefined) {
				@for (key of badgeKey(); track key) {
					<span class="starburst starburst-pop" role="img" [attr.aria-label]="badgeText()">
						<svg viewBox="0 0 100 100" aria-hidden="true">
							<polygon
								points="50,1 57.8,10.8 67.9,6.8 72.2,16.7 84.6,15.4 83.3,27.8 93.2,32.1 89.2,42.2 99,50 89.2,57.8 93.2,67.9 83.3,72.2 84.6,84.6 72.2,83.3 67.9,93.2 57.8,89.2 50,99 42.2,89.2 32.1,93.2 27.8,83.3 15.4,84.6 16.7,72.2 6.8,67.9 10.8,57.8 1,50 10.8,42.2 6.8,32.1 16.7,27.8 15.4,15.4 27.8,16.7 32.1,6.8 42.2,10.8"
								style="fill: var(--color-primary); stroke: color-mix(in oklab, black 28%, var(--color-primary)); stroke-width: 2; stroke-linejoin: round" />
							<circle cx="50" cy="50" r="34" style="fill: none; stroke: rgb(255 255 255 / 0.28); stroke-width: 1.5" />
						</svg>
						<span aria-hidden="true">
							<span class="starburst-value" [class.is-long]="badgeDigits() > 4" [class.is-xlong]="badgeDigits() > 5">{{ badgeDisplay() }}</span>
							@if (badgeLabel()) {
								<span class="starburst-label">{{ badgeLabel() }}</span>
							}
						</span>
					</span>
				}
			}
			<div class="page-header-figures">
				<ng-content />
			</div>
		</div>
		@if (progress() === undefined) {
			<div class="page-header-rule" aria-hidden="true"></div>
		} @else {
			<div
				class="sp-tube"
				[class.is-busy]="progress() === null"
				role="progressbar"
				[attr.aria-label]="progressLabel()"
				[attr.aria-valuemin]="0"
				[attr.aria-valuemax]="100"
				[attr.aria-valuenow]="progress() === null ? null : percent()">
				<span class="sp-fill" [style.width.%]="okPercent()"></span>
				@if (errPercent() > 0) {
					<span class="sp-err" [style.left.%]="okPercent()" [style.width.%]="errPercent()"></span>
				}
			</div>
		}
	`,
})
export class PageHeaderComponent {
	title = input.required<string>()
	size = input<'lg' | 'sm'>('lg')
	/** Draws the title in the error colour (the screen is in trouble). */
	red = input(false)
	/** The headline count on the starburst sticker; omit for none. */
	badge = input<number | string | null | undefined>(undefined)
	badgeLabel = input('')
	/** 0..1, `null` for an unknown total (the tube sweeps), `undefined` when idle (no tube). */
	progress = input<number | null | undefined>(undefined)
	/** Share of the filled part (0..1) to draw in the error colour, counted from its end. */
	errorShare = input(0)
	progressLabel = input('Progress')

	private decimal = new DecimalPipe('en-US')

	/** Changes with the title so it slams in again. */
	readonly titleKey = computed(() => [this.title()])
	/** Changes with the count so the sticker pops again. */
	readonly badgeKey = computed(() => [`${this.badge()}`])

	readonly badgeDisplay = computed(() => {
		const badge = this.badge()
		return typeof badge === 'number' ? this.decimal.transform(badge) ?? `${badge}` : `${badge ?? ''}`
	})
	readonly badgeDigits = computed(() => this.badgeDisplay().replace(/\D/g, '').length)
	readonly badgeText = computed(() => `${this.badgeDisplay()} ${this.badgeLabel()}`.trim())

	readonly percent = computed(() => Math.round(Math.min(1, Math.max(0, this.progress() ?? 0)) * 100))
	readonly errPercent = computed(() => {
		if (this.progress() === null) return 0
		return Math.round(this.percent() * Math.min(1, Math.max(0, this.errorShare())))
	})
	readonly okPercent = computed(() => (this.progress() === null ? 32 : this.percent() - this.errPercent()))
}
