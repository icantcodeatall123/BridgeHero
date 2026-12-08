<p align="center"><img src="src-angular/assets/images/logo.svg" width="72" alt="" /></p>
<h1 align="center">Bridge Hero</h1>
<p align="center">Search, download and manage rhythm game charts, and pull whole Guitar Hero and Rock Band setlists in one go.</p>
<p align="center"><a href="https://github.com/icantcodeatall123/BridgeHero/releases/latest/download/Bridge-Hero-Setup.exe"><b>Download for Windows</b></a> · <a href="https://github.com/icantcodeatall123/BridgeHero/releases/latest">Release notes</a></p>
<p align="center"><img src="docs/screenshot.jpg" alt="The Setlists tab: Guitar Hero and Rock Band games with their song counts and how much of each you already have" /></p>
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

1. Download **[Bridge-Hero-Setup.exe](https://github.com/icantcodeatall123/BridgeHero/releases/latest/download/Bridge-Hero-Setup.exe)** (Windows 10 or 11, 64-bit). The link always points to the newest version.
2. Run it. It installs for your user account, with no admin prompt, and adds a Start menu shortcut. The installer is
   not code-signed, so Windows SmartScreen may say it "protected your PC": choose **More info**, then **Run anyway**.
3. Open Bridge Hero from the Start menu and add your songs folder in Settings.

After that there is nothing to download by hand. Bridge Hero checks for a new version when it starts and every six
hours, downloads it in the background, and installs it silently when you close the app, so the next launch is the new
version. Settings shows when an update is ready and has a Restart now button if you want it straight away. To remove
it, use Windows Settings, Apps, Installed apps.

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

To ship an update to everyone who has the app installed (Windows):

1. Bump the version in `src-tauri/tauri.conf.json`, `package.json` and `src-tauri/Cargo.toml`.
2. Build the signed installer with the updater key in the environment (`TAURI_SIGNING_PRIVATE_KEY` and
   `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`): `npx tauri build --bundles nsis`.
3. Commit, tag `vX.Y.Z`, and push both.
4. Publish a GitHub release for the tag (not a draft, marked latest) with two assets:
   - the installer, renamed `Bridge-Hero-Setup.exe`, so the README's download link keeps working;
   - `latest.json`: `version`, `notes`, `pub_date`, and under `platforms` the keys `windows-x86_64` and
     `windows-x86_64-nsis`, each with the installer's `.sig` file contents as `signature` and its release download URL
     as `url`.

   With the GitHub CLI: `gh release create vX.Y.Z --latest Bridge-Hero-Setup.exe latest.json`.

Installed apps read `releases/latest/download/latest.json`, so they pick the release up within six hours (or on their
next start), download it, and install it when they close. The matching public key is in `src-tauri/tauri.conf.json`;
an update signed with any other key is rejected.

The Build and Release workflow (`.github/workflows/build-and-release.yaml`) can build macOS and Linux too. It needs
GitHub Actions enabled on this repository and the two signing values as repository secrets, and its Windows asset
names include the version, so rename the installer before publishing.

## Credits

Bridge and Chorus Encore are by [Geomitron](https://github.com/Geomitron). scan-chart and parse-sng are his libraries;
Bridge Hero's Rust versions are ports of them. Setlist data was compiled from public game and DLC track lists.

Licensed under GPL-3.0.
