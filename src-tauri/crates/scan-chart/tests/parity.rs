//! Parity harness: runs the Rust `scan_chart_folder` on every chart folder in `parity/corpus/` and
//! deep-compares the result with the JS output in `parity/expected/<folder>.json`.
//!
//! Generate the inputs with `node parity/fetch-corpus.mjs` and `node parity/dump-expected.mjs`.
//! The test is skipped (not failed) when they are absent. Set `PARITY_FILTER` to only run folders
//! whose name contains it.

use std::fs;
use std::path::{Path, PathBuf};

use scan_chart::{
    ChartFile, ChartFormat, ScanChartFolderConfig, parse_chart_file, scan_chart_folder_with_config,
    scan_ini,
};
use serde_json::Value;

const MAX_DIFFS_PER_CHART: usize = 25;

fn parity_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("parity")
}

/// Files in JS default sort order (UTF-16 code units), like `parity/dump-expected.mjs`.
fn read_chart_folder(folder: &Path) -> Vec<ChartFile> {
    let mut files: Vec<ChartFile> = fs::read_dir(folder)
        .unwrap_or_else(|err| panic!("reading {}: {err}", folder.display()))
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|t| t.is_file()))
        .map(|entry| {
            let data = fs::read(entry.path())
                .unwrap_or_else(|err| panic!("reading {}: {err}", entry.path().display()));
            ChartFile::new(entry.file_name().to_string_lossy().into_owned(), data)
        })
        .collect();
    files.sort_by(|a, b| a.file_name.encode_utf16().cmp(b.file_name.encode_utf16()));
    files
}

fn numbers_equal(a: f64, b: f64) -> bool {
    a == b || (a - b).abs() <= 1e-9 * a.abs().max(b.abs())
}

fn short(value: &Value) -> String {
    let text = value.to_string();
    if text.chars().count() > 160 {
        format!("{}...", text.chars().take(160).collect::<String>())
    } else {
        text
    }
}

fn compare(path: &str, expected: &Value, actual: &Value, diffs: &mut Vec<String>) {
    match (expected, actual) {
        (Value::Number(e), Value::Number(a)) => {
            let (e, a) = (
                e.as_f64().unwrap_or(f64::NAN),
                a.as_f64().unwrap_or(f64::NAN),
            );
            if !numbers_equal(e, a) {
                diffs.push(format!("{path}: expected {e} got {a}"));
            }
        }
        (Value::Array(e), Value::Array(a)) => {
            if e.len() != a.len() {
                diffs.push(format!(
                    "{path}: expected {} items got {}",
                    e.len(),
                    a.len()
                ));
            }
            for (i, (e, a)) in e.iter().zip(a.iter()).enumerate() {
                compare(&format!("{path}[{i}]"), e, a, diffs);
            }
        }
        (Value::Object(e), Value::Object(a)) => {
            for (key, e_value) in e {
                match a.get(key) {
                    Some(a_value) => compare(&format!("{path}.{key}"), e_value, a_value, diffs),
                    None => diffs.push(format!(
                        "{path}.{key}: missing (expected {})",
                        short(e_value)
                    )),
                }
            }
            for (key, a_value) in a {
                if !e.contains_key(key) {
                    diffs.push(format!("{path}.{key}: unexpected (got {})", short(a_value)));
                }
            }
        }
        _ => {
            if expected != actual {
                diffs.push(format!(
                    "{path}: expected {} got {}",
                    short(expected),
                    short(actual)
                ));
            }
        }
    }
}

/// `JSON.stringify` writes `albumArt.data` (a Uint8Array) as a huge `{"0":255,...}` object, which is slow to
/// parse in debug builds. This cuts it out of the JSON text (replacing it with `null`) and decodes it directly.
fn split_album_art_data(json: &str) -> (String, Option<Vec<u8>>) {
    const MARKER: &str = r#""data":{"0":"#;
    let Some(album_art) = json.find(r#""albumArt":{"#) else {
        return (json.to_string(), None);
    };
    let Some(relative) = json[album_art..].find(MARKER) else {
        return (json.to_string(), None);
    };
    let object_start = album_art + relative + r#""data":"#.len();
    let Some(object_len) = json[object_start..].find('}') else {
        return (json.to_string(), None);
    };
    let object = &json[object_start + 1..object_start + object_len];
    let bytes: Option<Vec<u8>> = object
        .split(',')
        .enumerate()
        .map(|(i, entry)| {
            let (key, value) = entry.split_once(':')?;
            (key.trim_matches('"') == i.to_string()).then_some(())?;
            value.parse::<u8>().ok()
        })
        .collect();
    match bytes {
        Some(bytes) => (
            format!(
                "{}null{}",
                &json[..object_start],
                &json[object_start + object_len + 1..]
            ),
            Some(bytes),
        ),
        None => (json.to_string(), None),
    }
}

#[test]
fn comparator_reports_differences() {
    let expected: Value =
        serde_json::from_str(r#"{"a":[1,2.5,{"b":"x"}],"c":null,"d":1}"#).expect("valid json");
    let actual: Value = serde_json::from_str(r#"{"a":[1,2.5000000000001,{"b":"y"}],"c":0,"e":1}"#)
        .expect("valid json");
    let mut diffs = Vec::new();
    compare("$", &expected, &actual, &mut diffs);
    assert_eq!(diffs.len(), 4, "{diffs:?}");
    assert!(diffs[0].starts_with("$.a[2].b"));

    let (json, data) =
        split_album_art_data(r#"{"albumArt":{"md5":"x","data":{"0":255,"1":216}},"z":1}"#);
    assert_eq!(json, r#"{"albumArt":{"md5":"x","data":null},"z":1}"#);
    assert_eq!(data, Some(vec![255, 216]));
}

/// The chart file `scanChartFolder` picks (`.chart`/`.mid`, preferring `notes.*`, then `.mid`) and its format.
fn select_chart_file(files: &[ChartFile]) -> Option<(&ChartFile, ChartFormat)> {
    let extension = |name: &str| name.rsplit('.').next().unwrap_or("").to_lowercase();
    let has_chart_name = |name: &str| name == "notes.chart" || name == "notes.mid";
    let mut chart_files: Vec<&ChartFile> = files
        .iter()
        .filter(|f| matches!(extension(&f.file_name).as_str(), "chart" | "mid"))
        .collect();
    chart_files.sort_by_key(|f| {
        (
            !has_chart_name(&f.file_name),
            extension(&f.file_name) != "mid",
        )
    });
    let file = chart_files.first()?;
    Some((
        file,
        if extension(&file.file_name) == "mid" {
            ChartFormat::Mid
        } else {
            ChartFormat::Chart
        },
    ))
}

#[test]
fn parse_chart_file_matches_js_on_corpus() {
    let corpus_dir = parity_dir().join("corpus");
    let expected_dir = parity_dir().join("expected");
    if !corpus_dir.is_dir() || !expected_dir.is_dir() {
        eprintln!("SKIPPED: parity corpus not found (see \"Parity harness\" in the crate README)");
        return;
    }
    let filter = std::env::var("PARITY_FILTER").unwrap_or_default();

    let mut checked = 0;
    let mut failures = Vec::new();
    let mut entries: Vec<PathBuf> = fs::read_dir(&expected_dir)
        .unwrap_or_else(|err| panic!("reading {}: {err}", expected_dir.display()))
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.to_string_lossy().ends_with(".parsed.json"))
        .collect();
    entries.sort();

    for expected_path in entries {
        let file_name = expected_path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let name = file_name.trim_end_matches(".parsed.json").to_string();
        let folder = corpus_dir.join(&name);
        if !name.contains(&filter) || !folder.is_dir() {
            continue;
        }
        let expected: Value =
            serde_json::from_str(&fs::read_to_string(&expected_path).unwrap_or_default())
                .unwrap_or_else(|err| panic!("parsing {}: {err}", expected_path.display()));

        let files = read_chart_folder(&folder);
        let Some((chart_file, format)) = select_chart_file(&files) else {
            failures.push(format!(
                "{name}: no chart file found, but the JS parsed one"
            ));
            continue;
        };
        let modifiers = scan_ini(&files)
            .metadata
            .map(|m| m.chart_modifiers())
            .unwrap_or_default();
        let actual = match parse_chart_file(&chart_file.data, format, &modifiers) {
            Ok(parsed) => serde_json::json!({ "ok": parsed }),
            Err(message) => serde_json::json!({ "error": message }),
        };

        let mut diffs = Vec::new();
        compare("$", &expected, &actual, &mut diffs);
        checked += 1;
        if !diffs.is_empty() {
            eprintln!(
                "MISMATCH (parseChartFile) {name} ({} differences):",
                diffs.len()
            );
            for diff in diffs.iter().take(MAX_DIFFS_PER_CHART) {
                eprintln!("    {diff}");
            }
            failures.push(name);
        }
    }

    eprintln!(
        "PARITY (parseChartFile): {}/{checked} charts identical to the JS output",
        checked - failures.len()
    );
    assert!(
        failures.is_empty(),
        "{} chart(s) differ from the JS output: {failures:?}",
        failures.len()
    );
}

#[test]
fn rust_port_matches_js_on_corpus() {
    let corpus_dir = parity_dir().join("corpus");
    let expected_dir = parity_dir().join("expected");
    if !corpus_dir.is_dir() || !expected_dir.is_dir() {
        eprintln!(
            "SKIPPED: parity corpus not found. Run `node parity/fetch-corpus.mjs` and `node parity/dump-expected.mjs` in {}",
            env!("CARGO_MANIFEST_DIR")
        );
        return;
    }
    let filter = std::env::var("PARITY_FILTER").unwrap_or_default();

    let mut folders: Vec<PathBuf> = fs::read_dir(&corpus_dir)
        .unwrap_or_else(|err| panic!("reading {}: {err}", corpus_dir.display()))
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_dir() && !path.to_string_lossy().ends_with(".partial"))
        .filter(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().contains(&filter))
        })
        .collect();
    folders.sort();

    let mut checked = 0;
    let mut identical = 0;
    let mut missing_expected = Vec::new();
    let mut failures = Vec::new();

    for folder in &folders {
        let name = folder
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let expected_path = expected_dir.join(format!("{name}.json"));
        let Ok(expected_text) = fs::read_to_string(&expected_path) else {
            missing_expected.push(name);
            continue;
        };
        let (expected_text, expected_album_art) = split_album_art_data(&expected_text);
        let expected: Value = serde_json::from_str(&expected_text)
            .unwrap_or_else(|err| panic!("parsing {}: {err}", expected_path.display()));

        // The expected output was dumped with `includeBChart` if any bchart is present
        let include_b_chart = expected
            .pointer("/notesData/trackHashes")
            .and_then(Value::as_array)
            .is_some_and(|hashes| hashes.iter().any(|h| !h["bchart"].is_null()));
        let files = read_chart_folder(folder);
        let mut result = scan_chart_folder_with_config(
            &files,
            ScanChartFolderConfig {
                include_md5: true,
                include_b_chart,
            },
        );
        let mut diffs = Vec::new();
        let actual_album_art = result
            .album_art
            .as_mut()
            .map(|album_art| std::mem::take(&mut album_art.data));
        let mut actual = serde_json::to_value(&result).expect("ScannedChart serializes");
        if let Some(expected_bytes) = expected_album_art {
            if actual_album_art.as_ref() != Some(&expected_bytes) {
                diffs.push(format!(
                    "$.albumArt.data: bytes differ ({} expected, {:?} actual)",
                    expected_bytes.len(),
                    actual_album_art.as_ref().map(Vec::len)
                ));
            }
            if let Some(data) = actual.pointer_mut("/albumArt/data") {
                *data = Value::Null;
            }
        } else if let Some(bytes) = actual_album_art
            && let Some(data) = actual.pointer_mut("/albumArt/data")
        {
            *data = serde_json::to_value(scan_chart::AlbumArt {
                data: bytes,
                md5: String::new(),
            })
            .expect("serializes")["data"]
                .take();
        }

        compare("$", &expected, &actual, &mut diffs);
        checked += 1;
        if diffs.is_empty() {
            identical += 1;
        } else {
            eprintln!("MISMATCH {name} ({} differences):", diffs.len());
            for diff in diffs.iter().take(MAX_DIFFS_PER_CHART) {
                eprintln!("    {diff}");
            }
            if diffs.len() > MAX_DIFFS_PER_CHART {
                eprintln!("    ... {} more", diffs.len() - MAX_DIFFS_PER_CHART);
            }
            failures.push(name);
        }
    }

    if !missing_expected.is_empty() {
        eprintln!(
            "WARNING: no expected JSON for {} folder(s): {:?} (run parity/dump-expected.mjs)",
            missing_expected.len(),
            missing_expected
        );
    }
    eprintln!("PARITY: {identical}/{checked} charts identical to the JS output");
    if checked == 0 {
        eprintln!("SKIPPED: no corpus folders with expected output");
        return;
    }
    assert!(
        failures.is_empty(),
        "{} chart(s) differ from the JS output: {failures:?}",
        failures.len()
    );
}
