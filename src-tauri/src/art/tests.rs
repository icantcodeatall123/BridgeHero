use std::io::Cursor;
use std::sync::Mutex;

use image::{DynamicImage, Rgb, RgbImage};

use super::*;

fn jpeg(w: u32, h: u32) -> Vec<u8> {
	let img = RgbImage::from_fn(w, h, |x, y| Rgb([(x * 4 % 256) as u8, (y * 4 % 256) as u8, 90]));
	let mut out = Cursor::new(Vec::new());
	DynamicImage::ImageRgb8(img).write_to(&mut out, image::ImageFormat::Jpeg).unwrap();
	out.into_inner()
}

fn png(w: u32, h: u32) -> Vec<u8> {
	imaging::encode_png(&RgbImage::from_pixel(w, h, Rgb([200, 10, 10]))).unwrap()
}

fn record(path: &Path, artist: &str, name: &str, album: &str) -> ChartRecord {
	ChartRecord {
		path: path.to_string_lossy().into_owned(),
		artist: artist.into(),
		name: name.into(),
		album: album.into(),
		last_scanned: "2026-01-01".into(),
		..Default::default()
	}
}

/// Adds charts to the catalog and returns their ids, in order.
fn add(db: &Db, charts: &[ChartRecord]) -> Vec<i64> {
	catalog::upsert_charts(db, charts).unwrap();
	charts.iter().map(|c| catalog::get_chart_by_path(db, &c.path).unwrap().unwrap().id).collect()
}

struct Harness {
	db: Db,
	http: reqwest::Client,
	events: Arc<Mutex<Vec<ArtDownloadProgress>>>,
}

impl Harness {
	fn new() -> Self {
		Harness { db: Db::open_in_memory().unwrap(), http: reqwest::Client::new(), events: Arc::default() }
	}

	fn ctx(&self) -> ArtCtx<'_> {
		let events = self.events.clone();
		ArtCtx { db: &self.db, http: &self.http, progress: Arc::new(move |p| events.lock().unwrap().push(p)) }
	}

	fn chart(&self, id: i64) -> ChartRecord {
		catalog::get_chart(&self.db, id).unwrap().unwrap()
	}
}

fn decode_file(bytes: &[u8]) -> DynamicImage {
	imaging::decode(bytes).unwrap()
}

#[test]
fn json_shapes_match_the_ts_interfaces() {
	let opts: ArtDownloadOptions =
		serde_json::from_value(serde_json::json!({ "chartId": 7, "imageUrl": "https://x/a.jpg", "outputPath": "D:/c", "type": "album" })).unwrap();
	assert_eq!((opts.chart_id, opts.kind, opts.output_path.as_deref()), (7, ImageKind::Album, Some("D:/c")));
	let opts: ArtDownloadOptions = serde_json::from_value(
		serde_json::json!({ "chartId": 7, "imageUrl": "u", "type": "background", "resize": { "width": 10, "height": 20 } }),
	)
	.unwrap();
	assert_eq!(opts.kind, ImageKind::Background);
	assert!(opts.output_path.is_none() && opts.resize.is_some());

	let bg: BackgroundGenerateOptions =
		serde_json::from_value(serde_json::json!({ "chartId": 1, "outputPath": "p", "style": "blur", "blurAmount": 20 })).unwrap();
	assert_eq!((bg.style.as_str(), bg.blur_amount), ("blur", Some(20.0)));
	let bg: BackgroundGenerateOptions = serde_json::from_value(serde_json::json!({ "chartId": 1, "style": "gradient", "blurAmount": "35" })).unwrap();
	assert_eq!(bg.blur_amount, Some(35.0));
	let bg: BackgroundGenerateOptions =
		serde_json::from_value(serde_json::json!({ "chartId": 1, "style": "solid", "baseColor": "#ff0000", "blurAmount": null })).unwrap();
	assert_eq!((bg.base_color.as_deref(), bg.blur_amount), (Some("#ff0000"), None));

	let progress = ArtDownloadProgress { phase: Phase::Downloading, percent: 40, message: "Downloading album: 40%".into(), chart_id: Some(3) };
	assert_eq!(
		serde_json::to_value(progress).unwrap(),
		serde_json::json!({ "phase": "downloading", "percent": 40, "message": "Downloading album: 40%", "chartId": 3 })
	);
	assert_eq!(serde_json::to_value(OpResult::ok()).unwrap(), serde_json::json!({ "success": true }));
	assert_eq!(serde_json::to_value(OpResult::err("x")).unwrap(), serde_json::json!({ "success": false, "error": "x" }));
	assert_eq!(serde_json::to_value(ChartAssets::default()).unwrap(), serde_json::json!({ "hasAlbumArt": false, "hasBackground": false }));
	assert_eq!(serde_json::to_value(BatchResult { success: 1, failed: 2, skipped: 3 }).unwrap(), serde_json::json!({ "success": 1, "failed": 2, "skipped": 3 }));
	assert_eq!(serde_json::to_value(DeleteCounts { success: 1, failed: 0 }).unwrap(), serde_json::json!({ "success": 1, "failed": 0 }));
}

#[test]
fn percent_rounds_and_clamps() {
	assert_eq!(percent(0, 0), 0);
	assert_eq!(percent(1, 3), 33);
	assert_eq!(percent(2, 3), 67);
	assert_eq!(percent(5, 4), 100);
}

#[test]
fn missing_art_lists_filter_sort_and_suggest() {
	let db = Db::open_in_memory().unwrap();
	let mut with_art = record(Path::new("D:/lib/a"), "Muse", "Hysteria", "Absolution");
	with_art.has_album_art = true;
	let no_album = record(Path::new("D:/lib/b"), "  Blink-182", "Dammit", "");
	let mut with_bg = record(Path::new("D:/lib/c"), "AC/DC", "Thunderstruck", "The Razors Edge");
	with_bg.has_background = true;
	add(&db, &[with_art, no_album, with_bg]);

	let missing_art = charts_missing(&db, ImageKind::Album, None).unwrap();
	let names: Vec<&str> = missing_art.iter().map(|m| m.chart_name.as_str()).collect();
	assert_eq!(names, vec!["Dammit", "Thunderstruck"], "sorted by artist (NOCASE), charts with art left out");
	assert_eq!(missing_art[0].suggested_query, "Blink-182 Dammit", "album falls back to the name; trimmed");
	assert_eq!(missing_art[0].chart_album, "");
	assert_eq!(missing_art[1].suggested_query, "AC/DC The Razors Edge");
	assert!(missing_art[1].has_background && !missing_art[1].has_album_art);
	assert_eq!(
		serde_json::to_value(&missing_art[1]).unwrap().as_object().unwrap().keys().cloned().collect::<Vec<_>>(),
		vec!["chartId", "chartName", "chartArtist", "chartAlbum", "chartPath", "hasBackground", "hasAlbumArt", "suggestedQuery"]
	);

	let missing_bg = charts_missing(&db, ImageKind::Background, Some(10)).unwrap();
	assert_eq!(missing_bg.iter().map(|m| m.chart_name.as_str()).collect::<Vec<_>>(), vec!["Dammit", "Hysteria"]);
	assert_eq!(charts_missing(&db, ImageKind::Background, Some(1)).unwrap().len(), 1, "limit applies");
}

#[tokio::test]
async fn generate_background_in_a_folder_chart() {
	let h = Harness::new();
	let dir = tempfile::tempdir().unwrap();
	std::fs::write(dir.path().join("album.jpg"), jpeg(80, 80)).unwrap();
	std::fs::write(dir.path().join("Background.JPG"), b"old").unwrap();
	std::fs::write(dir.path().join("background.webp"), b"kept").unwrap();
	let [id] = add(&h.db, &[record(dir.path(), "A", "N", "")])[..] else { unreachable!() };

	let opts = BackgroundGenerateOptions {
		chart_id: id,
		output_path: Some(dir.path().to_string_lossy().into_owned()),
		style: "blur".into(),
		base_color: None,
		album_art_path: None,
		blur_amount: Some(20.0),
	};
	let file = generate_background_for_chart(&h.ctx(), opts).await.unwrap();
	assert_eq!(file, dir.path().join("background.png").to_string_lossy());
	let chart = ChartContainer::open(dir.path()).unwrap();
	assert_eq!(chart.list().unwrap(), vec!["album.jpg", "background.png", "background.webp"], "old background.jpg replaced");
	let bg = decode_file(&chart.read("background.png").unwrap().unwrap());
	assert_eq!((bg.width(), bg.height()), (imaging::BG_WIDTH, imaging::BG_HEIGHT));
	assert!(h.chart(id).has_background);
	let phases: Vec<(Phase, u32)> = h.events.lock().unwrap().iter().map(|e| (e.phase, e.percent)).collect();
	assert_eq!(phases, vec![(Phase::Processing, 0), (Phase::Complete, 100)]);

	// Unreadable album art falls back to the gradient instead of failing.
	std::fs::write(dir.path().join("album.jpg"), b"not an image").unwrap();
	let opts = BackgroundGenerateOptions {
		chart_id: id,
		output_path: None,
		style: "blur".into(),
		base_color: Some("#000000".into()),
		album_art_path: None,
		blur_amount: None,
	};
	generate_background_for_chart(&h.ctx(), opts).await.unwrap();
	let bg = decode_file(&chart.read("background.png").unwrap().unwrap()).to_rgb8();
	assert_eq!(bg.get_pixel(0, 0), &Rgb([0, 0, 0]));
	assert_eq!(bg.get_pixel(imaging::BG_WIDTH - 1, imaging::BG_HEIGHT - 1), &Rgb(imaging::GRADIENT_END_COLOR));

	let missing = BackgroundGenerateOptions {
		chart_id: 9999,
		output_path: None,
		style: "gradient".into(),
		base_color: None,
		album_art_path: None,
		blur_amount: None,
	};
	let err = generate_background_for_chart(&h.ctx(), missing).await.unwrap_err();
	assert_eq!(err.to_string(), "Chart not found: 9999");
}

fn write_sng(path: &Path, files: Vec<(String, Vec<u8>)>) {
	sng::write_sng(path, &[("name".into(), "Song".into()), ("artist".into(), "Band".into())], &files, None).unwrap();
}

#[test]
fn save_album_art_into_an_sng() {
	let dir = tempfile::tempdir().unwrap();
	let path = dir.path().join("song.sng");
	write_sng(&path, vec![("notes.chart".into(), b"chart".to_vec()), ("ALBUM.JPG".into(), jpeg(8, 8)), ("song.opus".into(), vec![1, 2, 3])]);
	let chart = ChartContainer::open(&path).unwrap();
	assert_eq!(assets::find_named(&chart, ImageKind::Album).unwrap().as_deref(), Some("ALBUM.JPG"));

	let art = imaging::prepare_download(&jpeg(40, 40), None).unwrap();
	assets::save_image(&chart, ImageKind::Album, art.clone()).unwrap();

	let reopened = ChartContainer::open(&path).unwrap();
	assert_eq!(reopened.list().unwrap(), vec!["notes.chart", "song.opus", "album.png"], "old album.jpg replaced, other files kept");
	assert_eq!(reopened.read("album.png").unwrap().unwrap(), art);
	assert_eq!(reopened.read("song.opus").unwrap().unwrap(), vec![1, 2, 3]);
	assert_eq!(reopened.metadata().unwrap(), vec![("name".into(), "Song".into()), ("artist".into(), "Band".into())]);
	let shown = decode_file(&reopened.read("album.png").unwrap().unwrap());
	assert_eq!((shown.width(), shown.height()), (40, 40));
}

#[tokio::test]
async fn sng_charts_get_backgrounds_data_urls_and_deletes() {
	let h = Harness::new();
	let dir = tempfile::tempdir().unwrap();
	let path = dir.path().join("song.sng");
	write_sng(&path, vec![("notes.chart".into(), b"chart".to_vec()), ("album.png".into(), png(30, 30)), ("album.webp".into(), vec![0; 4])]);
	let [id] = add(&h.db, &[record(&path, "Band", "Song", "")])[..] else { unreachable!() };
	let path_str = path.to_string_lossy().into_owned();

	let assets_before = check_chart_assets(&h.db, id).await.unwrap();
	assert!(assets_before.has_album_art && !assets_before.has_background);
	assert_eq!(assets_before.album_art_path, Some(path.join("album.png").to_string_lossy().into_owned()));

	let opts = BackgroundGenerateOptions { chart_id: id, output_path: None, style: "blur".into(), base_color: None, album_art_path: None, blur_amount: None };
	let file = generate_background_for_chart(&h.ctx(), opts).await.unwrap();
	assert_eq!(file, path.join("background.png").to_string_lossy());
	let chart = ChartContainer::open(&path).unwrap();
	let bg = decode_file(&chart.read("background.png").unwrap().unwrap()).to_rgb8();
	assert_eq!(bg.dimensions(), (imaging::BG_WIDTH, imaging::BG_HEIGHT));
	assert_eq!(bg.get_pixel(960, 540), &Rgb([200, 10, 10]), "made from the solid red album art");
	assert!(h.chart(id).has_background);

	let album_url = image_data_url(path_str.clone(), ImageKind::Album).await.unwrap();
	assert!(album_url.starts_with("data:image/png;base64,iVBORw0KGgo"));
	assert!(image_data_url(path_str.clone(), ImageKind::Background).await.unwrap().starts_with("data:image/png;base64,"));

	let deleted = delete_art(&h.db, id, ImageKind::Album).await;
	assert_eq!(deleted, OpResult::ok());
	assert_eq!(ChartContainer::open(&path).unwrap().list().unwrap(), vec!["notes.chart", "background.png"]);
	assert!(!h.chart(id).has_album_art);
	assert_eq!(image_data_url(path_str.clone(), ImageKind::Album).await, None);
	assert_eq!(delete_art(&h.db, id, ImageKind::Album).await, OpResult::ok(), "nothing to delete is still a success");
}

#[tokio::test]
async fn data_urls_for_folders_and_bad_paths() {
	let dir = tempfile::tempdir().unwrap();
	let jpg = jpeg(10, 10);
	std::fs::write(dir.path().join("Album.JPEG"), &jpg).unwrap();
	std::fs::write(dir.path().join("background-2.png"), png(4, 4)).unwrap();
	let folder = dir.path().to_string_lossy().into_owned();
	assert_eq!(image_data_url(folder.clone(), ImageKind::Album).await, Some(imaging::data_url(&jpg, "Album.JPEG")));
	assert!(image_data_url(folder, ImageKind::Background).await.unwrap().starts_with("data:image/png;base64,"));
	assert_eq!(image_data_url(dir.path().join("missing").to_string_lossy().into_owned(), ImageKind::Album).await, None);
	assert_eq!(image_data_url(String::new(), ImageKind::Background).await, None);
}

#[tokio::test]
async fn check_assets_and_delete_in_a_folder() {
	let h = Harness::new();
	let dir = tempfile::tempdir().unwrap();
	std::fs::write(dir.path().join("album.jpg"), b"a").unwrap();
	std::fs::write(dir.path().join("background.png"), b"b").unwrap();
	std::fs::write(dir.path().join("background.gif"), b"c").unwrap();
	std::fs::write(dir.path().join("notes.mid"), b"m").unwrap();
	let mut rec = record(dir.path(), "A", "N", "");
	rec.has_background = true;
	let missing_dir = record(&dir.path().join("gone"), "B", "M", "");
	let [id, gone] = add(&h.db, &[rec, missing_dir])[..] else { unreachable!() };

	let found = check_chart_assets(&h.db, id).await.unwrap();
	assert_eq!(
		found,
		ChartAssets {
			has_album_art: true,
			has_background: true,
			album_art_path: Some(dir.path().join("album.jpg").to_string_lossy().into_owned()),
			background_path: Some(dir.path().join("background.png").to_string_lossy().into_owned()),
		}
	);
	assert_eq!(check_chart_assets(&h.db, gone).await.unwrap(), ChartAssets::default());
	assert_eq!(check_chart_assets(&h.db, 12345).await.unwrap_err().to_string(), "Chart not found: 12345");

	assert_eq!(delete_art(&h.db, 12345, ImageKind::Background).await, OpResult::err("Chart not found"));
	let failed = delete_art(&h.db, gone, ImageKind::Background).await;
	assert!(!failed.success && failed.error.is_some());

	let counts = batch_delete_backgrounds(&h.db, &[id, gone, 777]).await;
	assert_eq!(counts, DeleteCounts { success: 1, failed: 2 });
	assert_eq!(ChartContainer::open(dir.path()).unwrap().list().unwrap(), vec!["album.jpg", "notes.mid"]);
	assert!(!h.chart(id).has_background);
}

#[tokio::test]
async fn batch_generate_and_regenerate_continue_past_failures() {
	let h = Harness::new();
	let root = tempfile::tempdir().unwrap();
	let mk = |name: &str, files: &[(&str, Vec<u8>)]| {
		let dir = root.path().join(name);
		std::fs::create_dir(&dir).unwrap();
		for (file, bytes) in files {
			std::fs::write(dir.join(file), bytes).unwrap();
		}
		dir
	};
	let has_bg = mk("has_bg", &[("background.jpg", b"keep".to_vec()), ("album.png", png(8, 8))]);
	let has_art = mk("has_art", &[("album.png", png(8, 8))]);
	let bare = mk("bare", &[("notes.chart", b"n".to_vec())]);
	let sng_path = root.path().join("x.sng");
	write_sng(&sng_path, vec![("notes.chart".into(), b"n".to_vec()), ("album.jpg".into(), jpeg(16, 16))]);
	let gone = root.path().join("gone");
	let ids = add(
		&h.db,
		&[record(&has_bg, "a", "1", ""), record(&has_art, "b", "2", ""), record(&bare, "c", "3", ""), record(&sng_path, "d", "4", ""), record(&gone, "e", "5", "")],
	);
	let [bg_id, art_id, bare_id, sng_id, gone_id] = ids[..] else { unreachable!() };

	let mut batch = ids.clone();
	batch.push(4242); // not in the library
	let result = batch_generate_backgrounds(&h.ctx(), &batch).await;
	assert_eq!(result, BatchResult { success: 3, failed: 1, skipped: 2 });
	assert_eq!(std::fs::read(has_bg.join("background.jpg")).unwrap(), b"keep");
	assert!(has_art.join("background.png").is_file());
	let bare_bg = decode_file(&std::fs::read(bare.join("background.png")).unwrap()).to_rgb8();
	assert_eq!(bare_bg.get_pixel(0, 0), &Rgb(imaging::DEFAULT_COLOR), "no album art: gradient");
	assert!(ChartContainer::open(&sng_path).unwrap().read("background.png").unwrap().is_some());
	for id in [art_id, bare_id, sng_id] {
		assert!(h.chart(id).has_background, "chart {id}");
	}
	assert!(!h.chart(gone_id).has_background);

	// Regenerate: charts with art get a new background; the bare chart keeps its background (skipped); the missing
	// chart and the unknown id fail.
	let before = std::fs::read(bare.join("background.png")).unwrap();
	let result = batch_regenerate_backgrounds(&h.ctx(), &[bg_id, art_id, bare_id, gone_id, 4242], Some(0.0)).await;
	assert_eq!(result, BatchResult { success: 2, failed: 2, skipped: 1 });
	assert_eq!(std::fs::read(bare.join("background.png")).unwrap(), before);
	let names = ChartContainer::open(&has_bg).unwrap().list().unwrap();
	assert_eq!(names, vec!["album.png", "background.png"], "the old background.jpg was replaced");
	let sharp = decode_file(&std::fs::read(has_art.join("background.png")).unwrap()).to_rgb8();
	assert_eq!(sharp.get_pixel(10, 10), &Rgb([200, 10, 10]));
}

#[tokio::test]
async fn download_rejects_bad_urls_and_missing_charts() {
	let h = Harness::new();
	let dir = tempfile::tempdir().unwrap();
	let [id] = add(&h.db, &[record(dir.path(), "A", "N", "")])[..] else { unreachable!() };
	let opts = |url: &str, chart_id: i64| ArtDownloadOptions { chart_id, image_url: url.into(), output_path: None, kind: ImageKind::Album, resize: None };
	let err = download_image_for_chart(&h.ctx(), opts("file:///C:/Windows/win.ini", id)).await.unwrap_err();
	assert!(err.to_string().contains("http"), "{err}");
	assert!(download_image_for_chart(&h.ctx(), opts("not a url", id)).await.is_err());
	let err = download_image_for_chart(&h.ctx(), opts("https://example.invalid/a.jpg", 999)).await.unwrap_err();
	assert_eq!(err.to_string(), "Chart not found: 999");
	assert!(ChartContainer::open(dir.path()).unwrap().list().unwrap().is_empty(), "nothing written");
	assert!(!h.chart(id).has_album_art);
}

#[tokio::test]
#[ignore = "needs the network (iTunes Search API + Apple's image CDN)"]
async fn live_batch_fetch_album_art_into_folder_and_sng() {
	let h = Harness::new();
	let dir = tempfile::tempdir().unwrap();
	let folder = dir.path().join("muse");
	std::fs::create_dir(&folder).unwrap();
	let sng_path = dir.path().join("muse.sng");
	write_sng(&sng_path, vec![("notes.chart".into(), b"n".to_vec())]);
	let ids = add(&h.db, &[record(&folder, "Muse", "Hysteria", "Absolution"), record(&sng_path, "Muse", "Starlight", "Black Holes and Revelations")]);
	let result = batch_fetch_album_art(&h.ctx(), &ids).await;
	assert_eq!(result, BatchResult { success: 2, failed: 0, skipped: 0 });
	let art = decode_file(&std::fs::read(folder.join("album.png")).unwrap());
	assert_eq!((art.width(), art.height()), (600, 600));
	assert!(ChartContainer::open(&sng_path).unwrap().read("album.png").unwrap().is_some());
	assert!(ids.iter().all(|&id| h.chart(id).has_album_art));
	assert!(h.events.lock().unwrap().iter().any(|e| e.phase == Phase::Complete));
	// Second run skips both.
	assert_eq!(batch_fetch_album_art(&h.ctx(), &ids).await, BatchResult { success: 0, failed: 0, skipped: 2 });
}
