# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

(A desktop app: Angular in a Tauri 2 webview, frameless window with its own title bar, on Windows, macOS and Linux.)

## Users

Primary: rhythm-game players (Clone Hero, YARG and similar) who build and maintain a chart library on their PC. They sit at a desk monitor, mouse and keyboard, between play sessions: finding songs, filling gaps, pulling whole game setlists, and tidying what they already have. Confirmed: players first.

Secondary: charters who use the issue scanner and the library tools to check their own charts.

## Product Purpose

Bridge Hero searches Chorus Encore (the community chart index), downloads charts straight into the player's library, and manages that library: scanning it, fixing missing art, videos and lyrics, and finding problems. It adds a setlist mode that downloads a whole Guitar Hero or Rock Band setlist (disc and DLC) in one action, choosing the best available chart for every song.

Success: a player picks "Guitar Hero III", sees how much of it they can get and what is missing, presses one button, and ends up with a correctly named game folder in their library.

## Positioning

The desktop counterpart of Chorus Encore, rebuilt in Rust. Setlist mode is the thing no other chart tool does: it knows the complete setlists of 32 Guitar Hero and Rock Band games (with the full Rock Band DLC catalog) and prefers each game's own official rip, falling back to the same song from another official game, then a community chart, and never auto-picks variants (live, cover, co-op, remix).

## Operating Context

- Downloads land in a library folder the player sets in Settings; setlists go to `<setlist folder>/<Game>/` with DLC in a `DLC/` subfolder.
- Charts are Clone Hero format: a folder (song.ini, notes.chart or notes.mid, audio stems, album art, optional video) or a single `.sng` package.
- Sessions are bursty: search, queue many downloads, walk away, come back. Downloads run 2 at a time by default (1 to 4), retry, and resume after a restart.
- External tools: yt-dlp and ffmpeg, installable from the app, power video sync.
- Source icons: Chorus Encore tags every chart with a source icon (e.g. `gh3`, `rb3`); the same icons identify games in the Setlists tab. No box art.

## Capabilities and Constraints

- Tabs: Browse (search Encore, filters, chart preview, download), Setlists (new), Library (scan, browse, edit metadata, delete to Recycle Bin), Video (find and sync music videos), Art (album art and backgrounds), Lyrics (LRCLIB lyrics into charts), Tools (issue scan to Excel, tool installs), Settings.
- Themes: a set of daisyUI themes plus custom theme JSON import must keep working.
- Window: frameless with a custom title bar (drag region, minimize, maximize, close); zoom with Ctrl +/-/0 and Ctrl+wheel.
- Settings import from the Electron Bridge on first run; the library is rebuilt by rescanning.
- Updates come from the project's GitHub releases; no OS code signing.

## Brand Commitments

- Name: "Bridge Hero" (confirmed).
- Logo (confirmed 2026-12-07): just a guitar pick, flame orange with a chrome rim and a soft sheen, no artwork inside (`src-angular/assets/images/logo.svg`, source for the app icons in `src-tauri/icons/icon.svg`). The wordmark sets "Bridge Hero" in Metal Mania with "Hero" in flame orange.
- Look (pinned 2026-12-07): a Guitar Hero-style rhythm-game front end, stylish rather than costume, original rather than copied (no franchise logos, mascots, fonts or artwork), and never the lined or segmented bar-chart aesthetic.
- Heritage: a fork of Geomitron's Bridge, the desktop version of Chorus Encore; credit stays visible in About.
- License GPL-3.0.

## Evidence on Hand

- Real setlist data: 32 games, 1,397 Guitar Hero entries, 681 Rock Band disc entries, 2,901 Rock Band DLC songs (`src-tauri/data/setlists/`).
- Live chart data and album art from the Chorus Encore API; nothing about chart counts, users or match rates may be invented in the UI.
- `src-angular/assets/images/example.png` shows the previous Bridge UI.

## Product Principles

1. The library is the player's: never surprise-delete, rename or overwrite charts; deletions go to the Recycle Bin, duplicates are skipped, not replaced.
2. Show the match, not just the result: every automatic choice (which chart, which tier, why) is visible and overridable before anything downloads.
3. Bulk first, one at a time when it matters: selection, queues and batch actions are first-class across every tab.
4. Familiar over clever: a player who knows Bridge or Encore should find everything where they expect it.

## Accessibility & Inclusion

Keyboard reachable controls with visible focus, WCAG AA contrast in every built-in theme, and text that holds at the app's zoom range (0.3x to 3x).
