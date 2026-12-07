# scan-chart (Rust port)

A Rust port of [scan-chart](https://github.com/Geomitron/scan-chart) **v7.0.2** by Geomitron, the library that
scans Clone Hero chart folders (song.ini, notes.chart / notes.mid, album art, audio and video files) and produces
metadata, chart/folder/metadata issues, note counts, NPS, and the blake3 track and chart hashes used for
leaderboards. It targets exact behavioral parity with the JavaScript library: `serde_json::to_value` of a
`ScannedChart` equals `JSON.parse(JSON.stringify(scanChartFolder(files)))`.

## API

```rust
use scan_chart::{scan_chart_folder, ChartFile};

let files = vec![ChartFile::new("notes.chart", chart_bytes), ChartFile::new("song.ini", ini_bytes)];
let scanned = scan_chart_folder(&files); // never panics; malformed input yields issues/`None`s like the JS
let json = serde_json::to_value(&scanned)?;
```

| JS (`index.ts` exports)                         | Rust                                                                 |
| ----------------------------------------------- | -------------------------------------------------------------------- |
| `scanChartFolder(files, config?)`               | `scan_chart_folder(&[ChartFile])`, `scan_chart_folder_with_config(files, ScanChartFolderConfig)` |
| `parseChartFile(data, format, iniModifiers)`    | `parse_chart_file(&[u8], ChartFormat, &IniChartModifiers) -> Result<ParsedChart, String>` |
| `calculateTrackHash(parsedChart, instr, diff)`  | `calculate_track_hash(&ParsedChart, Instrument, Difficulty) -> Result<TrackHash, String>` |
| ini parsing (internal in JS)                    | `parse_ini(&[u8]) -> ParsedIni`, `scan_ini(&[ChartFile]) -> ScannedIni`, `default_metadata()` |
| `noteTypes`, `noteFlags`, interfaces            | `note_types`, `note_flags`, `ScannedChart`, `NotesData`, `ChartIssue`, ... |

`Err(String)` values carry the exact message the JS throws (the same text that ends up in a `badChart` issue).
All result types derive `Serialize, Deserialize, Debug, Clone` with JS property names and enum values. Numbers
are written like `JSON.stringify` does (integral values as integers, `NaN`/`Infinity` as `null`), properties the
JS leaves `undefined` are omitted, JS `null`s are `null`, and `Uint8Array`s (`albumArt.data`,
`trackHashes[].bchart`) serialize as `{"0":byte,"1":byte,...}` objects.

Dependencies: `serde`, `md5` (js-md5), `blake3` (@noble/hashes), `base64` (rfc4648 base64url, padded),
`encoding_rs` (WHATWG `TextDecoder`), `regex` (the .chart regexes, translated to JS `\s`/`.`/`\d` semantics),
`ryu-js` (JS `Number#toString`). `midi-file`, exifreader's dimension logic and the lodash/JS built-ins the
library relies on (`_.round`, `toFixed`, `parseFloat`, `Number()`, `trim`, object key ordering, ...) are
reimplemented in `src/chart/midi_file.rs`, `src/image.rs` and `src/js.rs`.

## Parity harness

```sh
cd src-tauri/crates/scan-chart
node parity/fetch-corpus.mjs      # downloads the charts listed in parity/corpus.json from Chorus Encore (~375 MB)
                                  # (--select re-picks a corpus via the search API and rewrites corpus.json)
node parity/make-synthetic.mjs    # generates ~90 synthetic edge-case folders (mutations + hand-built charts)
node parity/dump-expected.mjs     # runs the JS scan-chart from BridgeHero/node_modules on every folder
cargo test                        # tests/parity.rs compares every folder; skipped if the corpus is absent
```

`parity/corpus/` and `parity/expected/` are gitignored and fully reproducible from `corpus.json` and the
scripts. `tests/parity.rs` compares both `scan_chart_folder` and `parse_chart_file` output (floats within 1e-9
relative, everything else exact) and prints path-level diffs on mismatch; `PARITY_FILTER=<substring>` limits
it to matching folders. The corpus covers .chart and .mid, 4-lane/pro/5-lane drums, GHL, keys, vocals/lyrics,
open/tap/forced notes, solos, roll lanes, 2x kick, charts with issues, very old and very new charts; the
synthetic folders add folder-level issues, .ini quirks (UTF-16, legacy keys, bad lines, non-integers), truncated
and byte-flipped .chart/.mid files, MIDI parser errors, hand-built charts using every event type, HOPO
threshold boundaries, `includeBChart` output and unusual album art.

## Known differences from the JS

Everything in the corpus matches exactly. Where the JS has no sensible result, or relies on behavior a Rust
port cannot or should not reproduce, the port deliberately differs:

- **Inputs on which the JS never terminates.** A .mid whose variable-length quantity overflows to a negative
  event length makes `midi-file` move backwards forever; the port reports a `badChart` issue
  (`Invalid .mid file: negative event length`). A time signature whose measure length is zero or negative (for
  example `TS 4 1024`, whose denominator is `Infinity`, or a negative resolution) makes the
  `misalignedTimeSignature` check loop forever; the port stops advancing the beatline instead.
- **Album art dimensions.** exifreader is emulated for the formats album art uses: JPEG (SOF0/SOF2, Exif
  `ImageWidth`, XMP), PNG (IHDR, `eXIf`, XMP), WebP (VP8X), GIF, TIFF and XMP files. Not ported: HEIC/AVIF/JPEG
  XL dimensions (reported as `badAlbumArt`), exifreader's scoring between multiple Exif segments (the first one
  is used), Exif carried in PNG "Raw profile" text chunks, and full XML parsing of XMP (a lightweight scanner
  finds `ImageWidth`/`ImageHeight` properties, so malformed XMP that xmldom rejects can still be read).
- **Prototype pollution.** `__proto__` keys or sections in song.ini / .chart modify `Object.prototype` in the
  JS; the port ignores them.
- **Lone surrogates.** JS strings can hold lone UTF-16 surrogates (e.g. `Year` sliced in the middle of an emoji);
  Rust strings can't, so they become U+FFFD.
- `ParsedChart` phrases omit the internal `type`/`velocity`/`channel` fields the JS objects leak.

## License

MIT. This crate is a port of scan-chart, which is licensed under the MIT license:

```
MIT License

Copyright (c) Geo (Geomitron) and scan-chart contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

`src/chart/midi_file.rs` is a port of the parser of [midi-file](https://github.com/carter-thaxton/midi-file)
(MIT, Carter Thaxton). The album art dimension logic independently emulates the observable behavior of
[exifreader](https://github.com/mattiasw/ExifReader) (MPL-2.0); none of its code is included.
