//! One API over the two chart containers: a chart folder, or a `.sng` file.
//! Features that read or change chart files (art, lyrics, video, metadata) go through this, so they work for both.

use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChartContainer {
	Folder(PathBuf),
	Sng(PathBuf),
}

/// Changes to apply to a chart in one go (for `.sng` charts the whole file is rewritten once).
#[derive(Default)]
pub struct Edits {
	puts: Vec<(String, Source)>,
	removes: Vec<String>,
}

enum Source {
	Bytes(Vec<u8>),
	File(PathBuf),
}

impl Edits {
	/// Adds or replaces `name` (matched case-insensitively) with `bytes`.
	pub fn put_bytes(&mut self, name: &str, bytes: Vec<u8>) {
		self.puts.push((name.to_string(), Source::Bytes(bytes)));
	}
	/// Adds or replaces `name` with the contents of the file at `path` (the file is copied, not moved).
	pub fn put_file(&mut self, name: &str, path: &Path) {
		self.puts.push((name.to_string(), Source::File(path.to_path_buf())));
	}
	/// Removes `name` (matched case-insensitively) if present.
	pub fn remove(&mut self, name: &str) {
		self.removes.push(name.to_string());
	}
}

/// A real folder containing the chart's files: the chart folder itself, or a temporary extraction of a `.sng`.
pub struct Materialized {
	pub dir: PathBuf,
	temp: Option<PathBuf>,
}

impl Drop for Materialized {
	fn drop(&mut self) {
		if let Some(temp) = &self.temp {
			let _ = std::fs::remove_dir_all(temp);
		}
	}
}

fn check_name(name: &str) -> Result<()> {
	if name.is_empty() || name == "." || name == ".." || name.contains(['/', '\\', ':', '\0']) {
		bail!("invalid chart file name: {name:?}");
	}
	Ok(())
}

impl ChartContainer {
	pub fn open(path: &Path) -> Result<Self> {
		let meta = std::fs::metadata(path).with_context(|| format!("chart not found: {}", path.display()))?;
		if meta.is_dir() {
			Ok(ChartContainer::Folder(path.to_path_buf()))
		} else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("sng")) {
			Ok(ChartContainer::Sng(path.to_path_buf()))
		} else {
			bail!("not a chart folder or .sng file: {}", path.display())
		}
	}

	pub fn path(&self) -> &Path {
		match self {
			ChartContainer::Folder(p) | ChartContainer::Sng(p) => p,
		}
	}

	pub fn is_sng(&self) -> bool {
		matches!(self, ChartContainer::Sng(_))
	}

	/// Names of the chart's files (top level of a folder; every file of a `.sng`, without the virtual song.ini).
	pub fn list(&self) -> Result<Vec<String>> {
		match self {
			ChartContainer::Folder(dir) => {
				let mut names = Vec::new();
				for entry in std::fs::read_dir(dir)? {
					let entry = entry?;
					if entry.file_type()?.is_file() {
						names.push(entry.file_name().to_string_lossy().into_owned());
					}
				}
				names.sort();
				Ok(names)
			}
			ChartContainer::Sng(path) => {
				let mut reader = std::io::BufReader::new(std::fs::File::open(path)?);
				let header = sng::read_header(&mut reader)?;
				Ok(header.files.into_iter().map(|f| f.filename).collect())
			}
		}
	}

	/// The first file whose lowercase name satisfies `pred`.
	pub fn find(&self, pred: impl Fn(&str) -> bool) -> Result<Option<String>> {
		Ok(self.list()?.into_iter().find(|n| pred(&n.to_lowercase())))
	}

	pub fn read(&self, name: &str) -> Result<Option<Vec<u8>>> {
		check_name(name)?;
		match self {
			ChartContainer::Folder(dir) => {
				let Some(actual) = self.find(|n| n == name.to_lowercase())? else { return Ok(None) };
				Ok(Some(std::fs::read(dir.join(actual))?))
			}
			ChartContainer::Sng(path) => {
				let mut reader = std::io::BufReader::new(std::fs::File::open(path)?);
				let header = sng::read_header(&mut reader)?;
				let Some(actual) = header.files.iter().find(|f| f.filename.eq_ignore_ascii_case(name)).map(|f| f.filename.clone()) else {
					return Ok(None);
				};
				Ok(sng::read_file(&mut reader, &header, &actual)?)
			}
		}
	}

	/// Applies `edits`. Folder charts are changed file by file; `.sng` charts are rewritten atomically.
	pub fn edit(&self, edits: Edits) -> Result<()> {
		for (name, _) in &edits.puts {
			check_name(name)?;
		}
		for name in &edits.removes {
			check_name(name)?;
		}
		match self {
			ChartContainer::Folder(dir) => {
				// Every case-insensitive match, like the .sng branch (case-sensitive filesystems can hold several).
				let remove_matching = |name: &str, keep_exact: bool| -> Result<()> {
					for n in self.list()?.into_iter().filter(|n| n.eq_ignore_ascii_case(name)) {
						if keep_exact && n == name {
							continue;
						}
						match std::fs::remove_file(dir.join(&n)) {
							Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
							_ => {}
						}
					}
					Ok(())
				};
				for name in &edits.removes {
					remove_matching(name, false)?;
				}
				for (name, source) in edits.puts {
					// Replace an existing file with different casing rather than creating a near-duplicate.
					remove_matching(&name, true)?;
					let target = dir.join(&name);
					let tmp = dir.join(format!(".{name}.bridgehero-tmp"));
					match source {
						Source::Bytes(bytes) => std::fs::write(&tmp, bytes)?,
						Source::File(path) => {
							std::fs::copy(&path, &tmp)?;
						}
					}
					std::fs::rename(&tmp, &target).inspect_err(|_| {
						let _ = std::fs::remove_file(&tmp);
					})?;
				}
				Ok(())
			}
			ChartContainer::Sng(path) => {
				let (header, mut files) = sng::read_all(path)?;
				files.retain(|(n, _)| !edits.removes.iter().any(|r| r.eq_ignore_ascii_case(n)));
				for (name, source) in edits.puts {
					let bytes = match source {
						Source::Bytes(b) => b,
						Source::File(p) => std::fs::read(&p).with_context(|| format!("reading {}", p.display()))?,
					};
					match files.iter_mut().find(|(n, _)| n.eq_ignore_ascii_case(&name)) {
						Some(entry) => *entry = (name, bytes),
						None => files.push((name, bytes)),
					}
				}
				sng::write_sng(path, &header.metadata, &files, Some(header.xor_mask))?;
				Ok(())
			}
		}
	}

	/// A real folder with the chart's files, for tools like ffmpeg. For `.sng` charts this is a temporary extraction
	/// under `temp_root` that is deleted when the returned value is dropped (changes there are NOT saved; use `edit`).
	pub fn materialize(&self, temp_root: &Path) -> Result<Materialized> {
		match self {
			ChartContainer::Folder(dir) => Ok(Materialized { dir: dir.clone(), temp: None }),
			ChartContainer::Sng(path) => {
				let dir = temp_root.join(format!("sng-{}", uuid::Uuid::new_v4()));
				sng::extract_to_dir(path, &dir, true, &mut |_, _| true).map_err(|e| anyhow!("couldn't read {}: {e}", path.display()))?;
				Ok(Materialized { dir: dir.clone(), temp: Some(dir) })
			}
		}
	}

	/// The chart's `[song]` metadata: song.ini for folders, the header for `.sng` files. Keys are lowercase.
	pub fn metadata(&self) -> Result<Vec<(String, String)>> {
		match self {
			ChartContainer::Folder(_) => {
				let Some(bytes) = self.read("song.ini")? else { return Ok(Vec::new()) };
				Ok(parse_song_ini(&String::from_utf8_lossy(&bytes)))
			}
			ChartContainer::Sng(path) => {
				let mut reader = std::io::BufReader::new(std::fs::File::open(path)?);
				let header = sng::read_header(&mut reader)?;
				Ok(header.metadata.into_iter().map(|(k, v)| (k.to_lowercase(), v)).collect())
			}
		}
	}

	/// Sets metadata keys (e.g. `name`, `artist`). Folder charts keep the rest of song.ini untouched.
	pub fn update_metadata(&self, updates: &[(String, String)]) -> Result<()> {
		match self {
			ChartContainer::Folder(dir) => {
				let existing = self.read("song.ini")?.map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
				let updated = update_song_ini_text(&existing, updates);
				let actual = self.find(|n| n == "song.ini")?.unwrap_or_else(|| "song.ini".into());
				let tmp = dir.join(".song.ini.bridgehero-tmp");
				std::fs::write(&tmp, updated)?;
				std::fs::rename(&tmp, dir.join(actual))?;
				Ok(())
			}
			ChartContainer::Sng(path) => {
				let (header, files) = sng::read_all(path)?;
				let mut metadata = header.metadata.clone();
				for (key, value) in updates {
					match metadata.iter_mut().find(|(k, _)| k.eq_ignore_ascii_case(key)) {
						Some(entry) => entry.1 = value.clone(),
						None => metadata.push((key.clone(), value.clone())),
					}
				}
				sng::write_sng(path, &metadata, &files, Some(header.xor_mask))?;
				Ok(())
			}
		}
	}
}

/// Parses the `[song]` (or `[Song]`) section of a song.ini into lowercase keys.
pub fn parse_song_ini(text: &str) -> Vec<(String, String)> {
	let text = text.trim_start_matches('\u{feff}');
	let mut in_song = false;
	let mut saw_section = false;
	let mut out: Vec<(String, String)> = Vec::new();
	for line in text.lines() {
		let line = line.trim();
		if line.starts_with('[') && line.ends_with(']') {
			saw_section = true;
			in_song = line[1..line.len() - 1].trim().eq_ignore_ascii_case("song");
			continue;
		}
		if saw_section && !in_song {
			continue;
		}
		if let Some((k, v)) = line.split_once('=') {
			let key = k.trim().to_lowercase();
			if key.is_empty() || key.starts_with(';') || key.starts_with('#') {
				continue;
			}
			let value = v.trim().to_string();
			match out.iter_mut().find(|(ek, _)| *ek == key) {
				Some(e) => e.1 = value,
				None => out.push((key, value)),
			}
		}
	}
	out
}

/// Port of `updateSongIni` from CatalogHandler.ipc.ts: replaces existing keys in place, adds new ones after `[song]`.
pub fn update_song_ini_text(content: &str, updates: &[(String, String)]) -> String {
	let mut lines: Vec<String> = if content.is_empty() { Vec::new() } else { content.split('\n').map(|l| l.trim_end_matches('\r').to_string()).collect() };
	let has_section = content.to_lowercase().contains("[song]");
	for (key, value) in updates {
		let line_content = format!("{key} = {value}");
		let existing = lines.iter().position(|l| l.split_once('=').is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(key)));
		match existing {
			Some(i) => lines[i] = line_content,
			None if has_section => {
				let section = lines.iter().position(|l| l.to_lowercase().contains("[song]")).unwrap_or(0);
				lines.insert(section + 1, line_content);
			}
			None => lines.push(line_content),
		}
	}
	if !has_section && !lines.first().is_some_and(|l| l.starts_with('[')) {
		lines.insert(0, "[song]".into());
	}
	lines.join("\n")
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn song_ini_parse_and_update() {
		let ini = "\u{feff}[Song]\r\nname = Old\r\nArtist=X\r\n[other]\r\nname = nope\r\n";
		let parsed = parse_song_ini(ini);
		assert_eq!(parsed, vec![("name".into(), "Old".into()), ("artist".into(), "X".into())]);
		let updated = update_song_ini_text("[song]\nname = Old\ncharter = C", &[("name".into(), "New".into()), ("album".into(), "A".into())]);
		assert_eq!(updated, "[song]\nalbum = A\nname = New\ncharter = C");
		assert_eq!(update_song_ini_text("", &[("name".into(), "N".into())]), "[song]\nname = N");
	}

	#[test]
	fn folder_edits() {
		let dir = tempfile::tempdir().unwrap();
		std::fs::write(dir.path().join("Album.PNG"), b"old").unwrap();
		std::fs::write(dir.path().join("video.mp4"), b"v").unwrap();
		let chart = ChartContainer::open(dir.path()).unwrap();
		let mut edits = Edits::default();
		edits.put_bytes("album.png", b"new".to_vec());
		edits.remove("VIDEO.mp4");
		chart.edit(edits).unwrap();
		assert_eq!(chart.list().unwrap(), vec!["album.png"]);
		assert_eq!(chart.read("ALBUM.png").unwrap().unwrap(), b"new");
	}

	#[test]
	fn sng_edits_and_metadata_round_trip() {
		let dir = tempfile::tempdir().unwrap();
		let path = dir.path().join("c.sng");
		sng::write_sng(&path, &[("name".into(), "Song".into())], &[("notes.chart".into(), b"x".to_vec())], None).unwrap();
		let chart = ChartContainer::open(&path).unwrap();
		assert!(chart.is_sng());
		let mut edits = Edits::default();
		edits.put_bytes("album.png", vec![1, 2, 3]);
		chart.edit(edits).unwrap();
		assert_eq!(chart.list().unwrap(), vec!["notes.chart", "album.png"]);
		chart.update_metadata(&[("artist".into(), "A".into())]).unwrap();
		assert_eq!(chart.metadata().unwrap(), vec![("name".into(), "Song".into()), ("artist".into(), "A".into())]);
		let m = chart.materialize(dir.path()).unwrap();
		assert_eq!(std::fs::read(m.dir.join("album.png")).unwrap(), vec![1, 2, 3]);
		let temp = m.dir.clone();
		drop(m);
		assert!(!temp.exists());
	}

	#[test]
	fn rejects_traversal_names() {
		let dir = tempfile::tempdir().unwrap();
		let chart = ChartContainer::open(dir.path()).unwrap();
		let mut edits = Edits::default();
		edits.put_bytes("../evil.txt", vec![]);
		assert!(chart.edit(edits).is_err());
		assert!(chart.read("..\\x").is_err());
	}
}
