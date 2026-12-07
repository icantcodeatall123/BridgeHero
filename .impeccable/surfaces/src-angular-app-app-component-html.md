---
version: 1
slug: "src-angular-app-app-component-html"
primary_target: "src-angular/app/app.component.html"
related_targets: ["src-angular/app/components"]
---

# Surface: Bridge Hero app shell and tabs

Scope: the whole desktop app UI (title bar, Browse, Setlists, Library, Video, Art, Lyrics, Tools, Settings). Visitor mode: Operate.
Audience and job: rhythm-game players at a desk monitor, usually in a dim room between play sessions, finding charts, pulling whole game setlists, and keeping their library tidy. Constraints: daisyUI themes and custom theme JSON keep working (style through theme tokens), frameless window, zoom 0.3x-3x, familiar controls.
Memorable moment: picking "Guitar Hero III" in Setlists and watching its name drop into the lit marquee while the bulb row counts the songs being resolved.

## Direction contract

THESIS: A concert venue's marquee letterboard owns the one headline of every screen: what is showing, how much, and how far along. The app refuses the category default of a grey table with a purple accent button and a generic progress bar.

OWN-WORLD: Night-street ink ground (blue-black, two panel steps), bone text, one reversed plate per screen: the marquee, a backlit bone strip with slotted black condensed capitals (League Gothic) on thin letter-track ribs, red letters for trouble. Bulb amber is the action and selection colour. UI text in Barlow, tabular numerals. Marquee letters come in three fixed heights only (raise from the Emigre bitmap specimen: one form at locked size steps, never fluid). State is shape as well as colour (raise from the emission-line rail): lit bulb = official match or done, half bulb = fallback, hollow = missing, struck = error.

STORY: The player sees what each tab is showing and its size at a glance, acts in bulk, and always knows which chart was chosen and why before anything downloads.

FIRST VIEWPORT: Top: 40px title bar, wordmark left, tabs (Browse, Setlists, Library, Video, Art, Lyrics, Tools, Settings), window controls right, whole bar draggable. Setlists: marquee strip across the content top (selection name left at the large letter size, song count and size right, bulb row under it as resolve and download progress); below, a franchise-filtered grid of game cards (source icon, name, year, disc and DLC counts, owned share drawn as a proportional bar, a raise from the acetate tab rail); selecting games opens the review table on the right with tier and confidence per song and one "Download all" primary button.

FORM: Venue marquee letterboard, position 7 of the grounded list, seed key 328f59cc.

FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance

## Cited adaptations

- Browse: the search field owns the top of the screen (it is the task's first action), so Browse's one marquee plate is the bottom status strip (size sm): result count, download progress and failures. Every other tab carries its marquee at the top.
- Setlists: at the 940px minimum window there is no room for the picker and the review side by side, so the review replaces the game picker ("Change games" returns to it); the marquee keeps the selection's name and counts across both.
- Idle screens show the bulb row as unlit sockets; bulbs light only for progress (resolve, downloads, scans, batch jobs).
