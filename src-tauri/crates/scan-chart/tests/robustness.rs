//! Malformed input must never panic or hang: thousands of random mutations of small valid charts,
//! .ini files and images (plus corpus charts when `parity/corpus/` is present) are scanned.

use std::path::Path;
use std::time::{Duration, Instant};

use scan_chart::{ChartFile, ChartFormat, IniChartModifiers, parse_chart_file, scan_chart_folder};

/// xorshift64* (deterministic)
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next() % n as u64) as usize
        }
    }
}

fn mutate(rng: &mut Rng, data: &[u8]) -> Vec<u8> {
    let mut bytes = data.to_vec();
    for _ in 0..1 + rng.below(6) {
        match rng.below(6) {
            0 if !bytes.is_empty() => {
                let i = rng.below(bytes.len());
                bytes[i] = rng.next() as u8;
            }
            1 if !bytes.is_empty() => {
                let len = rng.below(bytes.len() + 1);
                bytes.truncate(len);
            }
            2 => {
                let i = rng.below(bytes.len() + 1);
                let insert: Vec<u8> = (0..1 + rng.below(8)).map(|_| rng.next() as u8).collect();
                bytes.splice(i..i, insert);
            }
            3 if bytes.len() > 2 => {
                let start = rng.below(bytes.len());
                let end = (start + rng.below(64)).min(bytes.len());
                let copy = bytes[start..end].to_vec();
                let at = rng.below(bytes.len() + 1);
                bytes.splice(at..at, copy);
            }
            4 if bytes.len() > 2 => {
                let start = rng.below(bytes.len());
                let end = (start + rng.below(32)).min(bytes.len());
                bytes.drain(start..end);
            }
            _ => {
                // Interesting values: 0, 0xFF, 0x80, digits, newlines, brackets
                const SPECIAL: [u8; 10] =
                    [0, 0xff, 0x80, 0x7f, b'0', b'9', b'\n', b'[', b']', b'='];
                if !bytes.is_empty() {
                    let i = rng.below(bytes.len());
                    bytes[i] = SPECIAL[rng.below(SPECIAL.len())];
                }
            }
        }
    }
    bytes
}

const CHART: &str = "[Song]\r\n{\r\n  Name = \"Robust\"\r\n  Resolution = 192\r\n  Offset = 0.1\r\n}\r\n[SyncTrack]\r\n{\r\n  0 = TS 4\r\n  0 = B 120000\r\n  384 = TS 3 3\r\n  768 = B 150000\r\n}\r\n[Events]\r\n{\r\n  0 = E \"section A\"\r\n  900 = E \"end\"\r\n}\r\n[ExpertSingle]\r\n{\r\n  0 = N 0 0\r\n  0 = S 2 400\r\n  48 = N 1 100\r\n  48 = N 5 0\r\n  96 = N 7 0\r\n  96 = N 2 0\r\n  100 = E solo\r\n  200 = N 6 0\r\n  200 = N 3 30\r\n  300 = E soloend\r\n}\r\n[ExpertDrums]\r\n{\r\n  0 = N 0 0\r\n  0 = N 32 0\r\n  0 = N 66 0\r\n  0 = N 2 0\r\n  0 = E mix_3_drums0d\r\n  96 = N 5 0\r\n  96 = N 4 0\r\n  96 = S 64 100\r\n  200 = S 65 50\r\n}\r\n[ExpertGHLGuitar]\r\n{\r\n  0 = N 8 0\r\n  0 = N 3 0\r\n  50 = N 7 0\r\n}\r\n";

fn midi() -> Vec<u8> {
    fn chunk(id: &[u8], data: &[u8]) -> Vec<u8> {
        let mut bytes = id.to_vec();
        bytes.extend_from_slice(&(data.len() as u32).to_be_bytes());
        bytes.extend_from_slice(data);
        bytes
    }
    let mut midi = chunk(b"MThd", &[0, 1, 0, 4, 0x01, 0xe0]);
    midi.extend(chunk(
        b"MTrk",
        &[
            0, 0xff, 0x51, 3, 0x07, 0xa1, 0x20, 0, 0xff, 0x58, 4, 4, 2, 24, 8, 0x83, 0x60, 0xff,
            0x51, 3, 0x06, 0x1a, 0x80, 0, 0xff, 0x2f, 0,
        ],
    ));
    let mut guitar = vec![0, 0xff, 0x03, 11];
    guitar.extend_from_slice(b"PART GUITAR");
    guitar.extend_from_slice(&[0, 0xff, 0x01, 16]);
    guitar.extend_from_slice(b"[ENHANCED_OPENS]");
    guitar.extend_from_slice(&[
        0, 0x90, 96, 100, 0, 0x90, 116, 100, 0x40, 0x80, 96, 0, 0, 0x90, 95, 100, 0x40, 0x80, 95,
        0, 0, 0x80, 116, 0,
    ]);
    guitar.extend_from_slice(&[
        0, 0xf0, 8, 0x50, 0x53, 0, 0, 0xff, 4, 1, 0xf7, 0x60, 0x90, 97, 100, 0x10, 97, 0, 0, 0xf0,
        8, 0x50, 0x53, 0, 0, 0xff, 4, 0, 0xf7,
    ]);
    guitar.extend_from_slice(&[0, 0xff, 0x2f, 0]);
    midi.extend(chunk(b"MTrk", &guitar));
    let mut drums = vec![0, 0xff, 0x03, 10];
    drums.extend_from_slice(b"PART DRUMS");
    drums.extend_from_slice(&[0, 0xff, 0x01, 23]);
    drums.extend_from_slice(b"[ENABLE_CHART_DYNAMICS]");
    drums.extend_from_slice(&[
        0, 0x90, 96, 1, 0, 0x90, 98, 127, 0, 0x90, 110, 100, 0x30, 0x80, 96, 0, 0, 0x80, 98, 0,
        0x30, 0x80, 110, 0, 0, 0xff, 0x2f, 0,
    ]);
    midi.extend(chunk(b"MTrk", &drums));
    let mut events = vec![0, 0xff, 0x03, 6];
    events.extend_from_slice(b"EVENTS");
    events.extend_from_slice(&[0, 0xff, 0x01, 15]);
    events.extend_from_slice(b"[section intro]");
    events.extend_from_slice(&[0x50, 0xff, 0x01, 5]);
    events.extend_from_slice(b"[end]");
    events.extend_from_slice(&[0, 0xff, 0x2f, 0]);
    midi.extend(chunk(b"MTrk", &events));
    midi
}

const INI: &str = "[song]\r\nname = <b>Robust</b>\r\nartist = A\r\ncharter = C\r\ndiff_guitar = 3\r\nhopo_frequency = 170\r\nchord_snap_threshold = 10\r\npro_drums = True\r\n";

fn png() -> Vec<u8> {
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    png.extend_from_slice(&13u32.to_be_bytes());
    png.extend_from_slice(b"IHDR");
    png.extend_from_slice(&500u32.to_be_bytes());
    png.extend_from_slice(&500u32.to_be_bytes());
    png.extend_from_slice(&[8, 2, 0, 0, 0, 0, 0, 0, 0]);
    png
}

fn jpeg() -> Vec<u8> {
    let mut jpeg = vec![0xff, 0xd8, 0xff, 0xe1, 0x00, 0x1c];
    jpeg.extend_from_slice(b"Exif\x00\x00II\x2a\x00\x08\x00\x00\x00\x01\x00\x00\x01\x03\x00\x01\x00\x00\x00\x00\x02\x00\x00");
    jpeg.extend_from_slice(&[
        0xff, 0xc0, 0x00, 0x11, 8, 0x01, 0xf4, 0x01, 0xf4, 3, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1,
        0xff, 0xda, 0, 4, 1, 2,
    ]);
    jpeg.extend_from_slice(&[0; 12]);
    jpeg
}

fn scan(chart_name: &str, chart: Vec<u8>, ini: Vec<u8>, album: Vec<u8>) {
    let files = vec![
        ChartFile::new("album.jpg", album),
        ChartFile::new(chart_name, chart),
        ChartFile::new("song.ini", ini),
        ChartFile::new("song.ogg", b"audio".to_vec()),
    ];
    let start = Instant::now();
    let result = scan_chart_folder(&files);
    assert!(
        start.elapsed() < Duration::from_secs(20),
        "scan took {:?}",
        start.elapsed()
    );
    // Serialization must never fail either (non-finite numbers become null)
    let _ = serde_json::to_string(&result).expect("serializable");
}

#[test]
fn random_mutations_never_panic() {
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    let midi = midi();
    for _ in 0..1500 {
        scan(
            "notes.chart",
            mutate(&mut rng, CHART.as_bytes()),
            mutate(&mut rng, INI.as_bytes()),
            mutate(&mut rng, &jpeg()),
        );
        scan(
            "notes.mid",
            mutate(&mut rng, &midi),
            INI.as_bytes().to_vec(),
            mutate(&mut rng, &png()),
        );
    }
}

#[test]
fn corpus_mutations_never_panic() {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("parity")
        .join("corpus");
    let Ok(entries) = std::fs::read_dir(&corpus) else {
        eprintln!("SKIPPED: parity corpus not found");
        return;
    };
    let mut rng = Rng(0x0123_4567_89ab_cdef);
    let mut folders: Vec<_> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    folders.sort();
    for folder in folders
        .iter()
        .filter(|f| !f.to_string_lossy().contains("synthetic"))
        .take(12)
    {
        for (name, format) in [
            ("notes.chart", ChartFormat::Chart),
            ("notes.mid", ChartFormat::Mid),
        ] {
            let Ok(data) = std::fs::read(folder.join(name)) else {
                continue;
            };
            for _ in 0..10 {
                let mutated = mutate(&mut rng, &data);
                let _ = parse_chart_file(&mutated, format, &IniChartModifiers::default());
            }
        }
    }
}

#[test]
fn inputs_that_hang_the_js_terminate() {
    // A time signature with an infinite denominator makes the beatline never advance (the JS loops forever)
    let chart = "[Song]\n{\nResolution = 192\n}\n[SyncTrack]\n{\n0 = TS 4 1024\n0 = B 120000\n500 = TS 4\n}\n[ExpertSingle]\n{\n0 = N 0 0\n}\n";
    let parsed = parse_chart_file(
        chart.as_bytes(),
        ChartFormat::Chart,
        &IniChartModifiers::default(),
    )
    .expect("parses");
    assert_eq!(parsed.time_signatures.len(), 2);
    let files = vec![ChartFile::new("notes.chart", chart.as_bytes().to_vec())];
    let result = scan_chart_folder(&files);
    assert!(result.notes_data.is_some());

    // A 5-byte variable-length quantity that overflows to a negative meta event length (the JS parser moves
    // backwards forever)
    let mut midi = b"MThd\x00\x00\x00\x06\x00\x01\x00\x01\x01\xe0MTrk".to_vec();
    let track = [0x00, 0xff, 0x01, 0x8f, 0xff, 0xff, 0xff, 0x00, b'a'];
    midi.extend_from_slice(&(track.len() as u32).to_be_bytes());
    midi.extend_from_slice(&track);
    let error = parse_chart_file(&midi, ChartFormat::Mid, &IniChartModifiers::default()).err();
    assert_eq!(
        error.as_deref(),
        Some("Invalid .mid file: negative event length")
    );
}
