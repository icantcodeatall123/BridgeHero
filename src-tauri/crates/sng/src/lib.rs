//! Reader and writer for the `.sng` chart container (`SNGPKG`), compatible with the `parse-sng` npm package.
//!
//! Layout (all integers little-endian):
//! ```text
//! "SNGPKG" | version: u32 | xorMask: [u8; 16]
//! metadataLen: u64 | metadataCount: u64 | (keyLen: i32, key, valueLen: i32, value) * metadataCount
//! fileMetaLen: u64 | fileCount: u64 | (filenameLen: u8, filename, contentsLen: u64, contentsIndex: u64) * fileCount
//! fileDataLen: u64 | masked file bytes
//! ```
//! Each file byte `i` (index within that file) is stored as `byte ^ xorMask[i % 16] ^ (i % 256)`.
//! `contentsIndex` is the absolute byte offset of the file's data in the `.sng`.

use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;

const IDENTIFIER: &[u8; 6] = b"SNGPKG";
const FIXED_HEADER_LEN: u64 = 6 + 4 + 16;
/// Header sections can't plausibly be larger than this; guards allocations against corrupt files.
const MAX_SECTION_LEN: u64 = 64 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum SngError {
	#[error("I/O error: {0}")]
	Io(#[from] io::Error),
	#[error("Not a .sng file (missing SNGPKG identifier)")]
	BadIdentifier,
	#[error("Corrupt .sng file: {0}")]
	Corrupt(String),
	#[error("Invalid input for .sng file: {0}")]
	InvalidInput(String),
}

pub type Result<T> = std::result::Result<T, SngError>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileMeta {
	pub filename: String,
	pub contents_len: u64,
	pub contents_index: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SngHeader {
	pub version: u32,
	pub xor_mask: [u8; 16],
	/// Metadata key/value pairs in file order (keys are unique; a later duplicate overwrites an earlier one, like `parse-sng`).
	pub metadata: Vec<(String, String)>,
	pub files: Vec<FileMeta>,
}

impl SngHeader {
	pub fn metadata_value(&self, key: &str) -> Option<&str> {
		self.metadata.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
	}
}

fn read_u32<R: Read>(r: &mut R) -> io::Result<u32> {
	let mut b = [0u8; 4];
	r.read_exact(&mut b)?;
	Ok(u32::from_le_bytes(b))
}
fn read_i32<R: Read>(r: &mut R) -> io::Result<i32> {
	let mut b = [0u8; 4];
	r.read_exact(&mut b)?;
	Ok(i32::from_le_bytes(b))
}
fn read_u64<R: Read>(r: &mut R) -> io::Result<u64> {
	let mut b = [0u8; 8];
	r.read_exact(&mut b)?;
	Ok(u64::from_le_bytes(b))
}

fn read_string<R: Read>(r: &mut R, len: usize, remaining: &mut u64, what: &str) -> Result<String> {
	if len as u64 > *remaining {
		return Err(SngError::Corrupt(format!("{what} length {len} exceeds its section")));
	}
	let mut buf = vec![0u8; len];
	r.read_exact(&mut buf).map_err(eof_to_corrupt)?;
	*remaining -= len as u64;
	// `parse-sng` decodes as UTF-8 with replacement; match that.
	Ok(String::from_utf8_lossy(&buf).into_owned())
}

fn eof_to_corrupt(err: io::Error) -> SngError {
	if err.kind() == io::ErrorKind::UnexpectedEof {
		SngError::Corrupt("file ended before the header could be parsed".into())
	} else {
		SngError::Io(err)
	}
}

/// Parses the header of a `.sng` stream. The reader is left positioned at the start of the file data section.
pub fn read_header<R: Read>(r: &mut R) -> Result<SngHeader> {
	let mut ident = [0u8; 6];
	r.read_exact(&mut ident).map_err(eof_to_corrupt)?;
	if &ident != IDENTIFIER {
		return Err(SngError::BadIdentifier);
	}
	let version = read_u32(r).map_err(eof_to_corrupt)?;
	let mut xor_mask = [0u8; 16];
	r.read_exact(&mut xor_mask).map_err(eof_to_corrupt)?;

	let metadata_len = read_u64(r).map_err(eof_to_corrupt)?;
	if !(8..=MAX_SECTION_LEN).contains(&metadata_len) {
		return Err(SngError::Corrupt(format!("invalid metadata section length {metadata_len}")));
	}
	let mut remaining = metadata_len - 8;
	let metadata_count = read_u64(r).map_err(eof_to_corrupt)?;
	let mut metadata: Vec<(String, String)> = Vec::new();
	for _ in 0..metadata_count {
		if remaining < 8 {
			return Err(SngError::Corrupt("metadata entries exceed their section".into()));
		}
		let key_len = read_i32(r).map_err(eof_to_corrupt)?;
		remaining -= 4;
		let key_len = usize::try_from(key_len).map_err(|_| SngError::Corrupt("negative metadata key length".into()))?;
		let key = read_string(r, key_len, &mut remaining, "metadata key")?;
		if remaining < 4 {
			return Err(SngError::Corrupt("metadata entries exceed their section".into()));
		}
		let value_len = read_i32(r).map_err(eof_to_corrupt)?;
		remaining -= 4;
		let value_len = usize::try_from(value_len).map_err(|_| SngError::Corrupt("negative metadata value length".into()))?;
		let value = read_string(r, value_len, &mut remaining, "metadata value")?;
		if let Some(existing) = metadata.iter_mut().find(|(k, _)| *k == key) {
			existing.1 = value;
		} else {
			metadata.push((key, value));
		}
	}
	if remaining != 0 {
		// Skip any padding the writer left inside the section.
		io::copy(&mut r.take(remaining), &mut io::sink())?;
	}

	let file_meta_len = read_u64(r).map_err(eof_to_corrupt)?;
	if !(8..=MAX_SECTION_LEN).contains(&file_meta_len) {
		return Err(SngError::Corrupt(format!("invalid file metadata section length {file_meta_len}")));
	}
	let mut remaining = file_meta_len - 8;
	let file_count = read_u64(r).map_err(eof_to_corrupt)?;
	let mut files = Vec::new();
	for _ in 0..file_count {
		if remaining < 1 {
			return Err(SngError::Corrupt("file entries exceed their section".into()));
		}
		let mut len = [0u8; 1];
		r.read_exact(&mut len).map_err(eof_to_corrupt)?;
		remaining -= 1;
		let filename = read_string(r, len[0] as usize, &mut remaining, "filename")?;
		if remaining < 16 {
			return Err(SngError::Corrupt("file entries exceed their section".into()));
		}
		let contents_len = read_u64(r).map_err(eof_to_corrupt)?;
		let contents_index = read_u64(r).map_err(eof_to_corrupt)?;
		remaining -= 16;
		files.push(FileMeta { filename, contents_len, contents_index });
	}
	if remaining != 0 {
		io::copy(&mut r.take(remaining), &mut io::sink())?;
	}
	// fileDataLen
	let _file_data_len = read_u64(r).map_err(eof_to_corrupt)?;

	Ok(SngHeader { version, xor_mask, metadata, files })
}

/// Unmasks (or masks; the operation is symmetric) `buf`, whose first byte is at `offset` within its file.
pub fn apply_mask(xor_mask: &[u8; 16], offset: u64, buf: &mut [u8]) {
	let mut cyclic = (offset % 256) as usize;
	for byte in buf.iter_mut() {
		*byte ^= xor_mask[cyclic % 16] ^ (cyclic as u8);
		cyclic = (cyclic + 1) % 256;
	}
}

/// Keys `parse-sng` writes first (in this order) when generating `song.ini`, with the defaults it omits.
const DEFAULT_METADATA: &[(&str, &str)] = &[
	("name", "Unknown Name"),
	("artist", "Unknown Artist"),
	("album", "Unknown Album"),
	("genre", "Unknown Genre"),
	("year", "Unknown Year"),
	("charter", "Unknown Charter"),
	("song_length", "0"),
	("diff_band", "-1"),
	("diff_guitar", "-1"),
	("diff_guitar_coop", "-1"),
	("diff_rhythm", "-1"),
	("diff_bass", "-1"),
	("diff_drums", "-1"),
	("diff_drums_real", "-1"),
	("diff_keys", "-1"),
	("diff_guitarghl", "-1"),
	("diff_guitar_coop_ghl", "-1"),
	("diff_rhythm_ghl", "-1"),
	("diff_bassghl", "-1"),
	("diff_vocals", "-1"),
	("preview_start_time", "-1"),
	("icon", ""),
	("loading_phrase", ""),
	("album_track", "16000"),
	("playlist_track", "16000"),
	("playlist", ""),
	("modchart", "False"),
	("delay", "0"),
	("hopo_frequency", "0"),
	("eighthnote_hopo", "False"),
	("multiplier_note", "0"),
	("video_start_time", "0"),
	("five_lane_drums", "False"),
	("pro_drums", "False"),
	("end_events", "True"),
];

/// Generates `song.ini` text from the header's metadata, byte-for-byte like `parse-sng`'s `generateSongIni`.
pub fn generate_song_ini(header: &SngHeader) -> String {
	if header.metadata.is_empty() {
		return "[song]\n".to_string();
	}
	let mut ini = String::from("[song]\n");
	for (key, default) in DEFAULT_METADATA {
		if let Some(value) = header.metadata_value(key)
			&& !value.is_empty() && value != *default {
				ini.push_str(&format!("{key} = {value}\n"));
			}
	}
	for (key, value) in &header.metadata {
		if DEFAULT_METADATA.iter().any(|(k, _)| k == key) {
			continue;
		}
		ini.push_str(&format!("{key} = {value}\n"));
	}
	ini
}

/// Rejects file names that could escape the destination folder or are unusable on common filesystems.
fn checked_filename(name: &str) -> Result<&str> {
	let bad = name.is_empty()
		|| name == "."
		|| name == ".."
		|| name.contains(['/', '\\', '\0'])
		|| name.contains(':')
		|| Path::new(name).is_absolute();
	if bad {
		return Err(SngError::Corrupt(format!("unsafe file name in .sng: {name:?}")));
	}
	Ok(name)
}

/// Progress callback: (bytes written so far, total bytes of all files).
pub type Progress<'a> = &'a mut dyn FnMut(u64, u64) -> bool;

/// Extracts every file in the `.sng` at `sng_path` into `dest_dir`, plus a generated `song.ini` when `generate_song_ini` is set.
///
/// `progress` is called periodically; returning `false` cancels extraction (returns `Ok(false)`).
pub fn extract_to_dir(sng_path: &Path, dest_dir: &Path, generate_song_ini_file: bool, progress: Progress) -> Result<bool> {
	let file = File::open(sng_path)?;
	let file_len = file.metadata()?.len();
	let mut reader = BufReader::with_capacity(1 << 20, file);
	let header = read_header(&mut reader)?;
	std::fs::create_dir_all(dest_dir)?;

	if generate_song_ini_file {
		std::fs::write(dest_dir.join("song.ini"), generate_song_ini(&header))?;
	}

	let total: u64 = header.files.iter().map(|f| f.contents_len).sum();
	let mut done = 0u64;
	let mut buf = vec![0u8; 1 << 20];
	for meta in &header.files {
		let name = checked_filename(&meta.filename)?;
		let end = meta
			.contents_index
			.checked_add(meta.contents_len)
			.ok_or_else(|| SngError::Corrupt("file range overflows".into()))?;
		if end > file_len {
			return Err(SngError::Corrupt(format!("\"{name}\" extends past the end of the .sng")));
		}
		reader.seek(SeekFrom::Start(meta.contents_index))?;
		let mut out = BufWriter::with_capacity(1 << 20, File::create(dest_dir.join(name))?);
		let mut offset = 0u64;
		while offset < meta.contents_len {
			let want = ((meta.contents_len - offset) as usize).min(buf.len());
			reader.read_exact(&mut buf[..want]).map_err(eof_to_corrupt)?;
			apply_mask(&header.xor_mask, offset, &mut buf[..want]);
			out.write_all(&buf[..want])?;
			offset += want as u64;
			done += want as u64;
			if !progress(done, total) {
				return Ok(false);
			}
		}
		out.flush()?;
	}
	Ok(true)
}

/// Reads one file's unmasked bytes out of a `.sng`.
pub fn read_file<R: Read + Seek>(reader: &mut R, header: &SngHeader, filename: &str) -> Result<Option<Vec<u8>>> {
	let Some(meta) = header.files.iter().find(|f| f.filename == filename) else {
		return Ok(None);
	};
	let len = usize::try_from(meta.contents_len).map_err(|_| SngError::Corrupt("file too large".into()))?;
	reader.seek(SeekFrom::Start(meta.contents_index))?;
	let mut buf = vec![0u8; len];
	reader.read_exact(&mut buf).map_err(eof_to_corrupt)?;
	apply_mask(&header.xor_mask, 0, &mut buf);
	Ok(Some(buf))
}

/// `(file name, contents)` pairs, in package order.
pub type NamedFiles = Vec<(String, Vec<u8>)>;

/// Reads the header and every file of a `.sng` into memory.
pub fn read_all(path: &Path) -> Result<(SngHeader, NamedFiles)> {
	let mut reader = BufReader::new(File::open(path)?);
	let header = read_header(&mut reader)?;
	let mut files = Vec::with_capacity(header.files.len());
	for meta in &header.files {
		let data = read_file(&mut reader, &header, &meta.filename)?.unwrap_or_default();
		files.push((meta.filename.clone(), data));
	}
	Ok((header, files))
}

/// Writes a `.sng` file. `metadata` is written in order; `files` are written in order with fresh absolute offsets.
/// A random xor mask is used unless `xor_mask` is given. The file is written to a temporary sibling and renamed into place.
pub fn write_sng(path: &Path, metadata: &[(String, String)], files: &[(String, Vec<u8>)], xor_mask: Option<[u8; 16]>) -> Result<()> {
	for (name, _) in files {
		checked_filename(name)?;
		if name.len() > 255 {
			return Err(SngError::InvalidInput(format!("file name longer than 255 bytes: {name}")));
		}
	}
	let xor_mask = xor_mask.unwrap_or_else(rand::random);

	let mut metadata_section = Vec::new();
	metadata_section.extend_from_slice(&(metadata.len() as u64).to_le_bytes());
	for (k, v) in metadata {
		let kl = i32::try_from(k.len()).map_err(|_| SngError::InvalidInput("metadata key too long".into()))?;
		let vl = i32::try_from(v.len()).map_err(|_| SngError::InvalidInput("metadata value too long".into()))?;
		metadata_section.extend_from_slice(&kl.to_le_bytes());
		metadata_section.extend_from_slice(k.as_bytes());
		metadata_section.extend_from_slice(&vl.to_le_bytes());
		metadata_section.extend_from_slice(v.as_bytes());
	}

	// File meta entries have a fixed size per file, so offsets can be computed up front.
	let file_meta_len: u64 = 8 + files.iter().map(|(n, _)| 1 + n.len() as u64 + 16).sum::<u64>();
	let data_start = FIXED_HEADER_LEN + 8 + metadata_section.len() as u64 + 8 + file_meta_len + 8;
	let mut file_meta_section = Vec::new();
	file_meta_section.extend_from_slice(&(files.len() as u64).to_le_bytes());
	let mut offset = data_start;
	for (name, data) in files {
		file_meta_section.push(name.len() as u8);
		file_meta_section.extend_from_slice(name.as_bytes());
		file_meta_section.extend_from_slice(&(data.len() as u64).to_le_bytes());
		file_meta_section.extend_from_slice(&offset.to_le_bytes());
		offset += data.len() as u64;
	}
	let file_data_len = offset - data_start;

	let tmp = path.with_extension("sng.partial");
	{
		let mut out = BufWriter::with_capacity(1 << 20, File::create(&tmp)?);
		out.write_all(IDENTIFIER)?;
		out.write_all(&1u32.to_le_bytes())?;
		out.write_all(&xor_mask)?;
		// metadataLen counts the 8-byte entry count plus the entries, which is exactly `metadata_section`.
		out.write_all(&(metadata_section.len() as u64).to_le_bytes())?;
		out.write_all(&metadata_section)?;
		out.write_all(&file_meta_len.to_le_bytes())?;
		out.write_all(&file_meta_section)?;
		out.write_all(&file_data_len.to_le_bytes())?;
		let mut buf = Vec::new();
		for (_, data) in files {
			buf.clear();
			buf.extend_from_slice(data);
			apply_mask(&xor_mask, 0, &mut buf);
			out.write_all(&buf)?;
		}
		out.flush()?;
		out.get_ref().sync_all()?;
	}
	std::fs::rename(&tmp, path)?;
	Ok(())
}

#[cfg(test)]
mod tests {
	use super::*;

	fn sample() -> (Vec<(String, String)>, NamedFiles) {
		let metadata = vec![
			("name".to_string(), "Cult of Personality".to_string()),
			("artist".to_string(), "Living Colour".to_string()),
			("diff_guitar".to_string(), "-1".to_string()),
			("custom_key".to_string(), "x".to_string()),
		];
		let big: Vec<u8> = (0..70_000u32).map(|i| (i * 7 % 251) as u8).collect();
		let files = vec![
			("notes.chart".to_string(), b"[Song]\n{\n}\n".to_vec()),
			("empty.txt".to_string(), Vec::new()),
			("song.ogg".to_string(), big),
		];
		(metadata, files)
	}

	#[test]
	fn mask_is_symmetric_and_offset_aware() {
		let mask = [3u8; 16];
		let original: Vec<u8> = (0..600u32).map(|i| i as u8).collect();
		let mut whole = original.clone();
		apply_mask(&mask, 0, &mut whole);
		// Masking in two chunks must equal masking at once.
		let mut a = original[..300].to_vec();
		let mut b = original[300..].to_vec();
		apply_mask(&mask, 0, &mut a);
		apply_mask(&mask, 300, &mut b);
		a.extend(b);
		assert_eq!(a, whole);
		apply_mask(&mask, 0, &mut whole);
		assert_eq!(whole, original);
	}

	#[test]
	fn round_trip_write_read_extract() {
		let dir = tempfile::tempdir().unwrap();
		let path = dir.path().join("x.sng");
		let (metadata, files) = sample();
		write_sng(&path, &metadata, &files, Some([9; 16])).unwrap();

		let (header, read) = read_all(&path).unwrap();
		assert_eq!(header.metadata, metadata);
		assert_eq!(read, files);

		let out = dir.path().join("out");
		let mut calls = 0;
		assert!(extract_to_dir(&path, &out, true, &mut |_, _| {
			calls += 1;
			true
		})
		.unwrap());
		assert!(calls > 0);
		for (name, data) in &files {
			assert_eq!(&std::fs::read(out.join(name)).unwrap(), data);
		}
		let ini = std::fs::read_to_string(out.join("song.ini")).unwrap();
		assert_eq!(ini, "[song]\nname = Cult of Personality\nartist = Living Colour\ncustom_key = x\n");
	}

	#[test]
	fn song_ini_matches_parse_sng_rules() {
		let header = SngHeader { version: 1, xor_mask: [0; 16], metadata: vec![], files: vec![] };
		assert_eq!(generate_song_ini(&header), "[song]\n");
		let header = SngHeader {
			version: 1,
			xor_mask: [0; 16],
			metadata: vec![
				("zzz".into(), "1".into()),
				("artist".into(), "A".into()),
				("name".into(), "N".into()),
				("album".into(), "Unknown Album".into()),
				("icon".into(), "".into()),
			],
			files: vec![],
		};
		// Default keys first in their fixed order (skipping defaults/empties), then the rest in file order.
		assert_eq!(generate_song_ini(&header), "[song]\nname = N\nartist = A\nzzz = 1\n");
	}

	#[test]
	fn rejects_garbage_and_truncation_without_panicking() {
		let dir = tempfile::tempdir().unwrap();
		let path = dir.path().join("bad.sng");
		std::fs::write(&path, b"NOTSNG....").unwrap();
		assert!(matches!(read_all(&path), Err(SngError::BadIdentifier)));

		let (metadata, files) = sample();
		let good = dir.path().join("good.sng");
		write_sng(&good, &metadata, &files, None).unwrap();
		let bytes = std::fs::read(&good).unwrap();
		for cut in [10usize, 40, 80, 120, bytes.len() - 5] {
			std::fs::write(&path, &bytes[..cut]).unwrap();
			let out = dir.path().join(format!("o{cut}"));
			assert!(extract_to_dir(&path, &out, false, &mut |_, _| true).is_err(), "cut at {cut} should fail");
		}
	}

	#[test]
	fn rejects_path_traversal_names() {
		let dir = tempfile::tempdir().unwrap();
		let path = dir.path().join("evil.sng");
		// Build a valid file, then patch a filename byte to '/' to simulate a malicious archive.
		write_sng(&path, &[], &[("aa.txt".into(), b"hi".to_vec())], Some([0; 16])).unwrap();
		let mut bytes = std::fs::read(&path).unwrap();
		let pos = bytes.windows(6).position(|w| w == b"aa.txt").unwrap();
		bytes[pos] = b'.';
		bytes[pos + 1] = b'/';
		std::fs::write(&path, &bytes).unwrap();
		let out = dir.path().join("out");
		assert!(extract_to_dir(&path, &out, false, &mut |_, _| true).is_err());
	}

	/// Compares extraction of a real `.sng` with a folder extracted by the JS `parse-sng` (generateSongIni: true).
	/// Run with `SNG_PARITY_FILE=<chart.sng> SNG_PARITY_DIR=<js extract dir> cargo test -p sng -- --ignored`.
	#[test]
	#[ignore]
	fn parity_with_parse_sng() {
		let file = std::env::var("SNG_PARITY_FILE").expect("SNG_PARITY_FILE");
		let js_dir = std::path::PathBuf::from(std::env::var("SNG_PARITY_DIR").expect("SNG_PARITY_DIR"));
		let dir = tempfile::tempdir().unwrap();
		assert!(extract_to_dir(Path::new(&file), dir.path(), true, &mut |_, _| true).unwrap());
		let mut js_names: Vec<_> = std::fs::read_dir(&js_dir).unwrap().map(|e| e.unwrap().file_name()).collect();
		let mut rs_names: Vec<_> = std::fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
		js_names.sort();
		rs_names.sort();
		assert_eq!(js_names, rs_names);
		for name in js_names {
			let a = std::fs::read(js_dir.join(&name)).unwrap();
			let b = std::fs::read(dir.path().join(&name)).unwrap();
			assert!(a == b, "{name:?} differs");
		}
	}

	#[test]
	fn cancel_stops_extraction() {
		let dir = tempfile::tempdir().unwrap();
		let path = dir.path().join("x.sng");
		let (metadata, files) = sample();
		write_sng(&path, &metadata, &files, None).unwrap();
		let out = dir.path().join("out");
		assert!(!extract_to_dir(&path, &out, false, &mut |_, _| false).unwrap());
	}
}
