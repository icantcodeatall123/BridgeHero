import { AfterViewInit, Component, ElementRef, HostBinding, ViewChild } from '@angular/core'

import { SearchBarComponent } from './search-bar/search-bar.component'
import { ResultTableComponent } from './result-table/result-table.component'
import { ChartSidebarComponent } from './chart-sidebar/chart-sidebar.component'
import { StatusBarComponent } from './status-bar/status-bar.component'

@Component({
	selector: 'app-browse',
	standalone: true,
	imports: [SearchBarComponent, ResultTableComponent, ChartSidebarComponent, StatusBarComponent],
	templateUrl: './browse.component.html',
})
export class BrowseComponent implements AfterViewInit {
	@HostBinding('class.contents') contents = true

	@ViewChild('chartSidebarDiv') chartSidebarDiv: ElementRef<HTMLDivElement>

	ngAfterViewInit(): void {
		this.adjustSidebarWidth()
		window.addEventListener('resize', this.adjustSidebarWidth.bind(this))
	}

	adjustSidebarWidth() {
		// Tall windows get a bigger album art column; narrow ones keep room for the results table.
		const newWidth = Math.round(Math.max(260, Math.min(window.innerHeight * 0.4, window.innerWidth * 0.3, 512)))
		this.chartSidebarDiv.nativeElement.style.width = `${newWidth}px`
	}
}
