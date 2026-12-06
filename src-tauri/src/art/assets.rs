//! Finding, replacing and deleting a chart's album art / background images. Everything goes through
//! [`ChartContainer`], so chart folders and `.sng` files behave the same.

use std::collections::HashSet;

use anyhow::Result;

use super::ImageKind;
use crate::chartfs::{ChartContainer, Edits};

/// Extensions Art Studio reads and replaces, in the order the TS checked them.
const READ_EXTS: [&str; 3] = ["png", "jpg", "jpeg"];
/// Extensions removed by the delete commands.
const DELETE_EXTS: [&str; 5] = [".png", ".jpg", ".jpeg", ".gif", ".webp"];

/// Files a new image of `kind` replaces: `album.png/jpg/jpeg`, or `background*.png/jpg/jpeg` (lowercase name).
pub fn is_replaced_by(kind: ImageKind, lower: &str) -> bool {
	match kind {
		ImageKind::Album => matches!(lower, "album.png" | "album.jpg" | "album.jpeg"),
		ImageKind::Background => lower.starts_with("background") && READ_EXTS.iter().any(|e| lower.ends_with(&format!(".{e}"))),
	}
}

/// Files the delete commands remove: `album*` / `background*` with a png/jpg/jpeg/gif/webp extension (lowercase name).
pub fn is_deletable(kind: ImageKind, lower: &str) -> bool {
	lower.starts_with(kind.stem()) && DELETE_EXTS.iter().any(|e| lower.ends_with(e))
}

/// `<stem>.png`, then `.jpg`, then `.jpeg` (case-insensitive): the file the TS's `existsSync` checks found.
pub fn find_named(chart: &ChartContainer, kind: ImageKind) -> Result<Option<String>> {
	let names = chart.list()?;
	Ok(READ_EXTS.iter().find_map(|ext| {
		let wanted = format!("{}.{ext}", kind.stem());
		names.iter().find(|n| n.eq_ignore_ascii_case(&wanted)).cloned()
	}))
}

/// The image to show for `kind`: [`find_named`], else (backgrounds) the first `background*.png/jpg/jpeg`.
pub fn find_image(chart: &ChartContainer, kind: ImageKind) -> Result<Option<String>> {
	if let Some(name) = find_named(chart, kind)? {
		return Ok(Some(name));
	}
	chart.find(|lower| is_replaced_by(kind, lower))
}

/// Saves `bytes` as `album.png` / `background.png`, removing the other files it replaces, in one edit (a `.sng` is
/// rewritten once). The old image is only removed once the new one is ready.
pub fn save_image(chart: &ChartContainer, kind: ImageKind, bytes: Vec<u8>) -> Result<()> {
	let target = kind.file_name();
	let mut edits = Edits::default();
	let mut seen = HashSet::new();
	for name in chart.list()? {
		let lower = name.to_lowercase();
		if lower != target && is_replaced_by(kind, &lower) && seen.insert(lower) {
			edits.remove(&name);
		}
	}
	edits.put_bytes(target, bytes);
	chart.edit(edits)
}

/// Deletes every [`is_deletable`] file of `kind`; returns whether anything was deleted.
pub fn delete_images(chart: &ChartContainer, kind: ImageKind) -> Result<bool> {
	let mut edits = Edits::default();
	let mut seen = HashSet::new();
	for name in chart.list()? {
		let lower = name.to_lowercase();
		// Removals match case-insensitively, so one per lowercase name.
		if is_deletable(kind, &lower) && seen.insert(lower) {
			edits.remove(&name);
		}
	}
	if seen.is_empty() {
		return Ok(false);
	}
	chart.edit(edits)?;
	Ok(true)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn name_rules_match_the_ts() {
		use ImageKind::*;
		assert!(is_replaced_by(Album, "album.jpeg"));
		assert!(!is_replaced_by(Album, "album.gif"));
		assert!(!is_replaced_by(Album, "album_old.png"));
		assert!(is_replaced_by(Background, "background2.jpg"));
		assert!(!is_replaced_by(Background, "background.webp"));
		assert!(!is_replaced_by(Background, "backgroundpng"));
		assert!(is_deletable(Album, "album.webp"));
		assert!(is_deletable(Album, "albumart.gif"));
		assert!(!is_deletable(Album, "album.ini"));
		assert!(is_deletable(Background, "background-1.jpeg"));
		assert!(!is_deletable(Background, "video.png"));
	}

	#[test]
	fn folder_save_find_and_delete() {
		let dir = tempfile::tempdir().unwrap();
		std::fs::write(dir.path().join("Album.JPG"), b"old jpg").unwrap();
		std::fs::write(dir.path().join("album.gif"), b"gif").unwrap();
		std::fs::write(dir.path().join("background2.jpg"), b"bg").unwrap();
		std::fs::write(dir.path().join("notes.chart"), b"n").unwrap();
		let chart = ChartContainer::open(dir.path()).unwrap();
		assert_eq!(find_named(&chart, ImageKind::Album).unwrap().as_deref(), Some("Album.JPG"));
		assert_eq!(find_named(&chart, ImageKind::Background).unwrap(), None);
		assert_eq!(find_image(&chart, ImageKind::Background).unwrap().as_deref(), Some("background2.jpg"));

		save_image(&chart, ImageKind::Album, b"png".to_vec()).unwrap();
		assert_eq!(chart.list().unwrap(), vec!["album.gif", "album.png", "background2.jpg", "notes.chart"]);
		save_image(&chart, ImageKind::Album, b"png2".to_vec()).unwrap();
		assert_eq!(chart.read("album.png").unwrap().unwrap(), b"png2");

		assert!(delete_images(&chart, ImageKind::Album).unwrap());
		assert_eq!(chart.list().unwrap(), vec!["background2.jpg", "notes.chart"]);
		assert!(!delete_images(&chart, ImageKind::Album).unwrap(), "nothing left to delete");
	}
}
