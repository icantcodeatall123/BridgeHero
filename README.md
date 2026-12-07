<h3 align="center">Bridge Hero</h3>
<p align="center">Search, download and manage rhythm game charts, and pull whole Guitar Hero and Rock Band setlists in one go.</p>
<hr>

**Bridge Hero** is a desktop app for players of Clone Hero, YARG and similar games. It searches
[Chorus Encore](https://www.enchor.us/), downloads charts straight into your library, and keeps that library
tidy. It is a Rust (Tauri 2) rebuild of [Bridge](https://github.com/Geomitron/Bridge) by Geomitron.

## Features

- **Browse** everything on Chorus Encore, with instrument, difficulty and advanced search, a chart preview, and
  multi-select downloads as chart folders or `.sng` files.
- **Setlists**: pick a game (Guitar Hero I to Warriors of Rock, Band Hero, the On Tour games, Rock Band 1 to 4,
  The Beatles, Green Day, LEGO, AC/DC Live, Blitz, the track packs, and the full Rock Band DLC catalog) and download
  its whole setlist. For every song Bridge Hero prefers the game's own official chart, then the same song from
  another official game, then a community chart; it never picks live, cover, co-op or remix versions on its own, and
  shows you every match before anything downloads. Each game lands in its own folder, with DLC in a `DLC` subfolder.
- **Downloads** run two at a time (one to four in Settings), retry on failure, skip charts you already have, and
  resume after a restart.
- **Library**: scan your chart folders (with a Rust port of scan-chart), filter, edit metadata, and move charts to the
  Recycle Bin.
- **Video, Art and Lyrics**: find and sync background videos (yt-dlp and ffmpeg, installable from the Tools tab),
  fetch album art and generate backgrounds, and add synced lyrics from LRCLIB. These work on `.sng` files too.
- **Tools**: the chart issue scanner writes an Excel report of problems in a folder of charts.
- Themes, including your own theme JSON.
- Automatic updates: new versions download in the background and install the next time you close the app.

On first start Bridge Hero imports your settings from Bridge, if you had it installed. Scan your library once in the
Library tab to rebuild the catalog.

## Install

Download the installer for your system from the [Releases](https://github.com/icantcodeatall123/BridgeHero/releases)
page (Windows, macOS and Linux). On Windows run `Bridge Hero_x.y.z_x64-setup.exe`: it installs for your user
account, with no admin prompt, and adds a Start menu shortcut. Builds are not code-signed, so Windows SmartScreen and
macOS Gatekeeper will ask you to confirm the first launch.

After that there is nothing to download by hand. Bridge Hero checks for a new version when it starts and every six
hours, downloads it in the background, and installs it silently when you close the app, so the next launch is the new
version. Settings shows when an update is ready and has a Restart now button if you want it straight away.

## Development

You need [Node.js](https://nodejs.org/) 22 or later and [Rust](https://rustup.rs/) (stable). On Linux, also install the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

```sh
npm install
npm run dev          # the app with live reload
npm run build:app    # installers in src-tauri/target/release/bundle
```

Layout:

- `src-angular/`: the UI (Angular 21, Tailwind 4, daisyUI 5).
- `src-shared/`: types shared by the UI and mirrored by the backend.
- `src-tauri/`: the Rust backend. `crates/sng` reads and writes `.sng` packages, `crates/scan-chart` is a port of
  scan-chart with a parity harness, and `data/setlists/` holds the setlist dataset (refreshed at runtime from this
  repository).

Tests: `cargo test --workspace` in `src-tauri`, and `npx ngc -p src-angular/tsconfig.angular.json --noEmit` to
type-check the UI.

### Releases

To ship an update to everyone who has the app installed:

1. Bump the version in `src-tauri/tauri.conf.json` (and `package.json`, `src-tauri/Cargo.toml`), commit, and push a
   matching tag, e.g. `git tag v4.0.2 && git push origin v4.0.2`.
2. The Build and Release workflow builds every platform, signs the update files, and drafts a GitHub release with
   `latest.json`.
3. Publish the draft. Installed apps pick it up within six hours (or on their next start), download it, and install
   it when they close.

The workflow needs the updater signing key as repository secrets: `TAURI_SIGNING_PRIVATE_KEY` (the private key file's
contents) and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. The matching public key is in `src-tauri/tauri.conf.json`; a release
signed with any other key is rejected by installed apps.

## Credits

Bridge and Chorus Encore are by [Geomitron](https://github.com/Geomitron). scan-chart and parse-sng are his libraries;
Bridge Hero's Rust versions are ports of them. Setlist data was compiled from public game and DLC track lists.

Licensed under GPL-3.0.
