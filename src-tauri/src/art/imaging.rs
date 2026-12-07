//! Pure-Rust image work for Art Studio (replaces the ffmpeg calls of ImageService.ts, so no ffmpeg is needed):
//! decoding with size limits, the "cover" scale+crop, a Gaussian blur, gradient/solid fills, PNG encoding, data URLs.

use std::io::Cursor;

use anyhow::{bail, Context, Result};
use base64::Engine;
use image::codecs::png::{CompressionType, FilterType as PngFilter, PngEncoder};
use image::imageops::{self, FilterType};
use image::{DynamicImage, ImageReader, Limits, Rgb, RgbImage};

/// Size of a generated `background.png` (same as the ffmpeg pipeline).
pub const BG_WIDTH: u32 = 1920;
pub const BG_HEIGHT: u32 = 1080;

/// Largest image file Art Studio reads, downloads or returns as a data URL.
pub const MAX_IMAGE_BYTES: usize = 40 * 1024 * 1024;
/// Largest width/height accepted when decoding.
const MAX_DIMENSION: u32 = 16_384;
/// Most memory a decoder may allocate.
const MAX_DECODE_ALLOC: u64 = 256 * 1024 * 1024;
/// Largest `resize` target accepted for downloads.
const MAX_RESIZE: u32 = 8192;

/// Blur sigma used when none is given (`blurAmount = 50` in the TS).
pub const DEFAULT_BLUR: f64 = 50.0;
/// ffmpeg's gblur accepts sigma up to 1024.
const MAX_BLUR: f64 = 1024.0;

/// Gradient colors of the TS fallback (`baseColor || '#1a1a2e'` to `#16213e`).
pub const DEFAULT_COLOR: [u8; 3] = [0x1a, 0x1a, 0x2e];
pub const GRADIENT_END_COLOR: [u8; 3] = [0x16, 0x21, 0x3e];

/// Decodes PNG/JPEG/GIF/WebP/BMP bytes, refusing oversized files and images.
pub fn decode(bytes: &[u8]) -> Result<DynamicImage> {
	if bytes.len() > MAX_IMAGE_BYTES {
		bail!("image is too large ({:.1} MB)", bytes.len() as f64 / 1e6);
	}
	let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().context("couldn't read the image")?;
	if reader.format().is_none() {
		bail!("not a supported image (PNG, JPEG, GIF, WebP or BMP)");
	}
	let mut limits = Limits::default();
	limits.max_image_width = Some(MAX_DIMENSION);
	limits.max_image_height = Some(MAX_DIMENSION);
	limits.max_alloc = Some(MAX_DECODE_ALLOC);
	reader.limits(limits);
	let image = reader.decode().context("couldn't decode the image")?;
	if image.width() == 0 || image.height() == 0 {
		bail!("the image is empty");
	}
	Ok(image)
}

/// ffmpeg's `scale=W:H:force_original_aspect_ratio=increase,crop=W:H`: the size the source is scaled to so it covers
/// the target, and the centered crop offset into that scaled image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cover {
	pub scaled_w: u64,
	pub scaled_h: u64,
	pub crop_x: u64,
	pub crop_y: u64,
}

/// `av_rescale(a, b, c)`: a * b / c rounded to nearest.
fn rescale(a: u64, b: u64, c: u64) -> u64 {
	(a * b + c / 2) / c.max(1)
}

pub fn cover_geometry(src_w: u32, src_h: u32, dst_w: u32, dst_h: u32) -> Cover {
	let (sw, sh, dw, dh) = (src_w.max(1) as u64, src_h.max(1) as u64, dst_w as u64, dst_h as u64);
	let scaled_w = rescale(dh, sw, sh).max(dw);
	let scaled_h = rescale(dw, sh, sw).max(dh);
	Cover { scaled_w, scaled_h, crop_x: (scaled_w - dw) / 2, crop_y: (scaled_h - dh) / 2 }
}

/// The rectangle `(x, y, w, h)` of the source that ends up in the cover crop. Cropping this first and scaling only it
/// gives the same picture as scale-then-crop without ever allocating the (possibly huge) scaled image.
pub fn cover_source_rect(src_w: u32, src_h: u32, dst_w: u32, dst_h: u32) -> (u32, u32, u32, u32) {
	let (src_w, src_h) = (src_w.max(1), src_h.max(1));
	let cover = cover_geometry(src_w, src_h, dst_w, dst_h);
	let sx = cover.scaled_w as f64 / src_w as f64;
	let sy = cover.scaled_h as f64 / src_h as f64;
	let w = ((dst_w as f64 / sx).round() as u32).clamp(1, src_w);
	let h = ((dst_h as f64 / sy).round() as u32).clamp(1, src_h);
	let x = ((cover.crop_x as f64 / sx).round() as u32).min(src_w - w);
	let y = ((cover.crop_y as f64 / sy).round() as u32).min(src_h - h);
	(x, y, w, h)
}

/// Scales `image` to cover `dst_w`×`dst_h` (keeping its aspect ratio) and crops the center, like the ffmpeg filter.
/// Bicubic (Catmull-Rom) sampling, ffmpeg's default scaler.
pub fn cover_crop(image: &DynamicImage, dst_w: u32, dst_h: u32) -> RgbImage {
	let (x, y, w, h) = cover_source_rect(image.width(), image.height(), dst_w, dst_h);
	let cropped = image.crop_imm(x, y, w, h).to_rgb8();
	if (w, h) == (dst_w, dst_h) {
		cropped
	} else {
		imageops::resize(&cropped, dst_w, dst_h, FilterType::CatmullRom)
	}
}

/// `blurAmount` as a sigma: missing or not a number -> 50 (the TS default); clamped to ffmpeg's 0..=1024.
pub fn blur_sigma(blur_amount: Option<f64>) -> f64 {
	match blur_amount {
		Some(v) if v.is_finite() => v.clamp(0.0, MAX_BLUR),
		_ => DEFAULT_BLUR,
	}
}

/// Widths (all odd) of `n` successive box filters whose combined variance approximates a Gaussian of `sigma`
/// (Wells 1986 / Kutskir). A width of 1 is the identity.
pub fn boxes_for_gauss(sigma: f64, n: usize) -> Vec<usize> {
	if n == 0 || sigma.is_nan() || sigma <= 0.0 {
		return vec![1; n];
	}
	let nf = n as f64;
	let ideal = (12.0 * sigma * sigma / nf + 1.0).sqrt();
	let mut lower = ideal.floor() as u64;
	if lower.is_multiple_of(2) {
		lower = lower.saturating_sub(1);
	}
	let lower = lower.max(1);
	let upper = lower + 2;
	let l = lower as f64;
	let m_ideal = (12.0 * sigma * sigma - nf * l * l - 4.0 * nf * l - 3.0 * nf) / (-4.0 * l - 4.0);
	let m = m_ideal.round().clamp(0.0, nf) as usize;
	(0..n).map(|i| if i < m { lower as usize } else { upper as usize }).collect()
}

/// Standard deviation of a chain of box filters of the given widths (for tests and sanity checks).
#[cfg(test)]
fn boxes_sigma(widths: &[usize]) -> f64 {
	widths.iter().map(|&w| ((w * w) as f64 - 1.0) / 12.0).sum::<f64>().sqrt()
}

// The blur works on 8.8 fixed-point samples (value << 8 in a u16) so rounding between its six passes doesn't
// darken or band the result. Window sums fit a u32: 65280 * (2 * r + 1) with r <= ~1100 (sigma <= 1024).

/// One horizontal box-blur pass (radius `r`, edges replicated) over packed RGB rows.
fn box_blur_rows(src: &[u16], dst: &mut [u16], width: usize, r: usize) {
	let win = (2 * r + 1) as u32;
	let half = win / 2;
	let last = width - 1;
	for (row, out) in src.chunks_exact(width * 3).zip(dst.chunks_exact_mut(width * 3)) {
		let px = |x: usize| &row[x * 3..x * 3 + 3];
		let mut sum = [0u32; 3];
		for k in 0..=2 * r {
			let x = k.saturating_sub(r).min(last);
			for (s, &v) in sum.iter_mut().zip(px(x)) {
				*s += v as u32;
			}
		}
		for (x, out_px) in out.as_chunks_mut::<3>().0.iter_mut().enumerate() {
			for (o, s) in out_px.iter_mut().zip(&sum) {
				*o = ((s + half) / win) as u16;
			}
			let add = px((x + r + 1).min(last));
			let sub = px(x.saturating_sub(r));
			for ((s, &a), &b) in sum.iter_mut().zip(add).zip(sub) {
				*s = *s + a as u32 - b as u32;
			}
		}
	}
}

/// One vertical box-blur pass (radius `r`, edges replicated); keeps a running sum per column so it reads row by row.
fn box_blur_cols(src: &[u16], dst: &mut [u16], width: usize, height: usize, r: usize) {
	let stride = width * 3;
	let win = (2 * r + 1) as u32;
	let half = win / 2;
	let last = height - 1;
	let row = |y: usize| &src[y * stride..(y + 1) * stride];
	let mut sums = vec![0u32; stride];
	for k in 0..=2 * r {
		for (s, &v) in sums.iter_mut().zip(row(k.saturating_sub(r).min(last))) {
			*s += v as u32;
		}
	}
	for (y, out) in dst.chunks_exact_mut(stride).enumerate() {
		for (o, s) in out.iter_mut().zip(&sums) {
			*o = ((s + half) / win) as u16;
		}
		let add = row((y + r + 1).min(last));
		let sub = row(y.saturating_sub(r));
		for ((s, &a), &b) in sums.iter_mut().zip(add).zip(sub) {
			*s = *s + a as u32 - b as u32;
		}
	}
}

/// Gaussian blur with standard deviation `sigma` in pixels (like ffmpeg's `gblur=sigma=`, capped at its 1024),
/// approximated by three box blurs per axis. Runs in time independent of sigma.
pub fn gaussian_blur(image: &mut RgbImage, sigma: f64) {
	let (width, height) = (image.width() as usize, image.height() as usize);
	if width == 0 || height == 0 {
		return;
	}
	let radii: Vec<usize> = boxes_for_gauss(sigma.min(MAX_BLUR), 3).into_iter().map(|w| (w - 1) / 2).filter(|&r| r > 0).collect();
	if radii.is_empty() {
		return;
	}
	let buf: &mut [u8] = image;
	let mut work: Vec<u16> = buf.iter().map(|&v| (v as u16) << 8).collect();
	let mut tmp = vec![0u16; work.len()];
	for r in radii {
		box_blur_rows(&work, &mut tmp, width, r);
		box_blur_cols(&tmp, &mut work, width, height, r);
	}
	for (out, &v) in buf.iter_mut().zip(&work) {
		*out = ((v as u32 + 128) >> 8) as u8;
	}
}

/// The album-art background: cover-crop to 1920×1080, then blur (sigma 0 = no blur).
pub fn blurred_background(art: &[u8], sigma: f64) -> Result<RgbImage> {
	let image = decode(art)?;
	let mut background = cover_crop(&image, BG_WIDTH, BG_HEIGHT);
	if sigma > 0.0 {
		gaussian_blur(&mut background, sigma);
	}
	Ok(background)
}

/// Parses an ffmpeg-style color: `#RRGGBB`, `0xRRGGBB`, `RRGGBB` (an `@alpha` suffix or trailing alpha byte is
/// ignored), CSS `#RGB`, or a basic color name.
pub fn parse_color(input: &str) -> Option<[u8; 3]> {
	let s = input.split('@').next().unwrap_or("").trim();
	let hex = |h: &str| -> Option<[u8; 3]> {
		if !h.bytes().all(|b| b.is_ascii_hexdigit()) {
			return None;
		}
		let byte = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
		match h.len() {
			6 | 8 => Some([byte(0)?, byte(2)?, byte(4)?]),
			3 => {
				let nib = |i: usize| u8::from_str_radix(&h[i..i + 1], 16).ok().map(|v| v * 17);
				Some([nib(0)?, nib(1)?, nib(2)?])
			}
			_ => None,
		}
	};
	if let Some(h) = s.strip_prefix('#').or_else(|| s.strip_prefix("0x")).or_else(|| s.strip_prefix("0X")) {
		return hex(h);
	}
	if s.len() == 6
		&& let Some(c) = hex(s)
	{
		return Some(c);
	}
	let rgb: u32 = match s.to_ascii_lowercase().as_str() {
		"black" => 0x000000,
		"white" => 0xffffff,
		"red" => 0xff0000,
		"green" => 0x008000,
		"lime" => 0x00ff00,
		"blue" => 0x0000ff,
		"yellow" => 0xffff00,
		"cyan" | "aqua" => 0x00ffff,
		"magenta" | "fuchsia" => 0xff00ff,
		"gray" | "grey" => 0x808080,
		"silver" => 0xc0c0c0,
		"maroon" => 0x800000,
		"olive" => 0x808000,
		"purple" => 0x800080,
		"teal" => 0x008080,
		"navy" => 0x000080,
		"orange" => 0xffa500,
		_ => return None,
	};
	Some([(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8])
}

/// A linear gradient from `c0` at the top-left corner to `c1` at the bottom-right corner, i.e. ffmpeg's
/// `gradients=c0=..:c1=..:x0=0:y0=0:x1=W:y1=H` (each pixel projected onto the diagonal).
pub fn gradient(width: u32, height: u32, c0: [u8; 3], c1: [u8; 3]) -> RgbImage {
	let (dx, dy) = (width as f64, height as f64);
	let len_sq = (dx * dx + dy * dy).max(1.0);
	RgbImage::from_fn(width, height, |x, y| {
		let t = ((x as f64 * dx + y as f64 * dy) / len_sq).clamp(0.0, 1.0);
		let mix = |a: u8, b: u8| (a as f64 + (b as f64 - a as f64) * t).round() as u8;
		Rgb([mix(c0[0], c1[0]), mix(c0[1], c1[1]), mix(c0[2], c1[2])])
	})
}

/// The background used when there is no (usable) album art: `style: 'solid'` gives a solid `baseColor`, anything
/// else the gradient from `baseColor` (default #1a1a2e) to #16213e.
pub fn fallback_background(style: &str, base_color: Option<&str>) -> RgbImage {
	let base = base_color.map(str::trim).filter(|c| !c.is_empty());
	let c0 = match base.map(|c| (c, parse_color(c))) {
		Some((_, Some(color))) => color,
		Some((raw, None)) => {
			log::warn!("Art Studio: unknown background color {raw:?}, using the default");
			DEFAULT_COLOR
		}
		None => DEFAULT_COLOR,
	};
	if style == "solid" {
		RgbImage::from_pixel(BG_WIDTH, BG_HEIGHT, Rgb(c0))
	} else {
		gradient(BG_WIDTH, BG_HEIGHT, c0, GRADIENT_END_COLOR)
	}
}

fn png_encoder(out: &mut Vec<u8>) -> PngEncoder<&mut Vec<u8>> {
	PngEncoder::new_with_quality(out, CompressionType::Default, PngFilter::Adaptive)
}

pub fn encode_png(image: &RgbImage) -> Result<Vec<u8>> {
	let mut out = Vec::new();
	image.write_with_encoder(png_encoder(&mut out)).context("couldn't encode PNG")?;
	Ok(out)
}

fn encode_png_dynamic(image: &DynamicImage) -> Result<Vec<u8>> {
	let mut out = Vec::new();
	image.write_with_encoder(png_encoder(&mut out)).context("couldn't encode PNG")?;
	Ok(out)
}

/// The MIME type of image bytes, from their signature.
pub fn sniff_mime(bytes: &[u8]) -> Option<&'static str> {
	if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
		Some("image/png")
	} else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
		Some("image/jpeg")
	} else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
		Some("image/gif")
	} else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
		Some("image/webp")
	} else if bytes.starts_with(b"BM") {
		Some("image/bmp")
	} else {
		None
	}
}

/// `data:<mime>;base64,...`. The type comes from the bytes; failing that from the name like the TS (`.png` -> PNG,
/// anything else JPEG).
pub fn data_url(bytes: &[u8], file_name: &str) -> String {
	let mime = sniff_mime(bytes).unwrap_or(if file_name.to_lowercase().ends_with(".png") { "image/png" } else { "image/jpeg" });
	format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))
}

/// Turns downloaded bytes into the PNG that is saved: checks they are a real image, applies an optional
/// `resize` (cover-crop to exactly that size), and converts non-PNG images (e.g. iTunes JPEGs) to PNG so
/// `album.png` / `background.png` really are PNGs. PNG downloads without a resize are kept byte for byte.
pub fn prepare_download(bytes: &[u8], resize: Option<(u32, u32)>) -> Result<Vec<u8>> {
	let image = decode(bytes)?;
	match resize {
		Some((w, h)) => encode_png(&cover_crop(&image, w.clamp(1, MAX_RESIZE), h.clamp(1, MAX_RESIZE))),
		None if sniff_mime(bytes) == Some("image/png") => Ok(bytes.to_vec()),
		None => encode_png_dynamic(&image),
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use image::GenericImageView;

	#[test]
	fn cover_geometry_matches_ffmpeg() {
		// Square album art: scaled to 1920x1920, cropped 420 px from the top.
		assert_eq!(cover_geometry(600, 600, 1920, 1080), Cover { scaled_w: 1920, scaled_h: 1920, crop_x: 0, crop_y: 420 });
		assert_eq!(cover_geometry(1920, 1080, 1920, 1080), Cover { scaled_w: 1920, scaled_h: 1080, crop_x: 0, crop_y: 0 });
		// Very wide and very tall sources.
		assert_eq!(cover_geometry(4000, 100, 1920, 1080), Cover { scaled_w: 43200, scaled_h: 1080, crop_x: 20640, crop_y: 0 });
		assert_eq!(cover_geometry(100, 4000, 1920, 1080), Cover { scaled_w: 1920, scaled_h: 76800, crop_x: 0, crop_y: 37860 });
		// Downscaling a big image keeps the aspect ratio.
		assert_eq!(cover_geometry(3840, 2400, 1920, 1080), Cover { scaled_w: 1920, scaled_h: 1200, crop_x: 0, crop_y: 60 });
	}

	#[test]
	fn cover_source_rect_is_centered_and_in_bounds() {
		assert_eq!(cover_source_rect(600, 600, 1920, 1080), (0, 131, 600, 338));
		assert_eq!(cover_source_rect(1920, 1080, 1920, 1080), (0, 0, 1920, 1080));
		assert_eq!(cover_source_rect(4000, 100, 1920, 1080), (1911, 0, 178, 100));
		assert_eq!(cover_source_rect(100, 4000, 1920, 1080), (0, 1972, 100, 56));
		assert_eq!(cover_source_rect(1, 1, 1920, 1080), (0, 0, 1, 1));
		assert_eq!(cover_source_rect(0, 0, 1920, 1080), (0, 0, 1, 1), "degenerate sizes don't panic");
		for (w, h) in [(600, 600), (1000, 1000), (3000, 2000), (640, 480), (4000, 100), (100, 4000), (7, 3)] {
			let (x, y, rw, rh) = cover_source_rect(w, h, 1920, 1080);
			assert!(x + rw <= w && y + rh <= h, "{w}x{h}");
			// Centered (to within rounding).
			assert!((x as i64 * 2 + rw as i64 - w as i64).abs() <= 2, "{w}x{h}");
			assert!((y as i64 * 2 + rh as i64 - h as i64).abs() <= 2, "{w}x{h}");
			if rw > 20 && rh > 20 {
				let aspect = rw as f64 / rh as f64;
				assert!((aspect - 16.0 / 9.0).abs() < 0.05, "{w}x{h}: {aspect}");
			}
		}
	}

	#[test]
	fn cover_crop_output_size_and_content() {
		// Left half red, right half blue, 400x400: the crop keeps both halves.
		let src = RgbImage::from_fn(400, 400, |x, _| if x < 200 { Rgb([255, 0, 0]) } else { Rgb([0, 0, 255]) });
		let out = cover_crop(&DynamicImage::ImageRgb8(src), 192, 108);
		assert_eq!(out.dimensions(), (192, 108));
		assert_eq!(out.get_pixel(5, 50), &Rgb([255, 0, 0]));
		assert_eq!(out.get_pixel(186, 50), &Rgb([0, 0, 255]));
	}

	#[test]
	fn boxes_approximate_the_requested_sigma() {
		assert_eq!(boxes_for_gauss(0.0, 3), vec![1, 1, 1]);
		assert_eq!(boxes_for_gauss(-5.0, 3), vec![1, 1, 1]);
		assert_eq!(boxes_for_gauss(f64::NAN, 3), vec![1, 1, 1]);
		assert_eq!(boxes_for_gauss(20.0, 3), vec![39, 39, 41]);
		assert_eq!(boxes_for_gauss(50.0, 3), vec![99, 99, 101]);
		for sigma in [5.0, 10.0, 20.0, 35.0, 50.0, 200.0, 1024.0] {
			let boxes = boxes_for_gauss(sigma, 3);
			assert!(boxes.iter().all(|w| w % 2 == 1), "{boxes:?}");
			let got = boxes_sigma(&boxes);
			assert!((got - sigma).abs() / sigma < 0.05, "sigma {sigma}: boxes {boxes:?} give {got}");
		}
	}

	#[test]
	fn blur_sigma_defaults_and_clamps() {
		assert_eq!(blur_sigma(None), 50.0);
		assert_eq!(blur_sigma(Some(f64::NAN)), 50.0);
		assert_eq!(blur_sigma(Some(20.0)), 20.0);
		assert_eq!(blur_sigma(Some(0.0)), 0.0);
		assert_eq!(blur_sigma(Some(-3.0)), 0.0);
		assert_eq!(blur_sigma(Some(5000.0)), 1024.0);
	}

	#[test]
	fn blur_spreads_a_point_symmetrically_and_keeps_flat_areas() {
		let mut flat = RgbImage::from_pixel(30, 20, Rgb([10, 200, 77]));
		gaussian_blur(&mut flat, 8.0);
		assert!(flat.pixels().all(|p| *p == Rgb([10, 200, 77])), "a flat image stays flat (edges replicated)");

		// A 5x5 white square in the middle of a black 61x61 image.
		let mut dot = RgbImage::from_fn(61, 61, |x, y| if (28..=32).contains(&x) && (28..=32).contains(&y) { Rgb([255; 3]) } else { Rgb([0; 3]) });
		let before: u64 = dot.as_raw().iter().map(|&v| v as u64).sum();
		gaussian_blur(&mut dot, 3.0);
		let center = dot.get_pixel(30, 30)[0];
		assert!(center > 0 && center < 255, "the square is spread out: {center}");
		assert_eq!(dot.get_pixel(25, 30), dot.get_pixel(35, 30));
		assert_eq!(dot.get_pixel(30, 25), dot.get_pixel(30, 35));
		assert!(dot.get_pixel(27, 30)[0] > dot.get_pixel(23, 30)[0], "falls off with distance");
		let after: u64 = dot.as_raw().iter().map(|&v| v as u64).sum();
		assert!((after as f64 - before as f64).abs() / (before as f64) < 0.02, "brightness preserved: {before} -> {after}");

		// Radii much larger than the image don't panic, and sigma 0 is a no-op.
		let mut tiny = RgbImage::from_fn(3, 2, |x, y| Rgb([(x * 80) as u8, (y * 100) as u8, 5]));
		let copy = tiny.clone();
		gaussian_blur(&mut tiny, 0.0);
		assert_eq!(tiny, copy);
		gaussian_blur(&mut tiny, 1024.0);
		let mut one = RgbImage::from_pixel(1, 1, Rgb([9, 9, 9]));
		gaussian_blur(&mut one, 50.0);
		assert_eq!(one.get_pixel(0, 0), &Rgb([9, 9, 9]));
	}

	#[test]
	fn colors_gradient_and_fallbacks() {
		assert_eq!(parse_color("#1a1a2e"), Some([0x1a, 0x1a, 0x2e]));
		assert_eq!(parse_color("0xFF8000"), Some([255, 128, 0]));
		assert_eq!(parse_color("ff8000@0.5"), Some([255, 128, 0]));
		assert_eq!(parse_color("#f80"), Some([255, 136, 0]));
		assert_eq!(parse_color("#ff800080"), Some([255, 128, 0]));
		assert_eq!(parse_color(" Navy "), Some([0, 0, 128]));
		assert_eq!(parse_color("#ééé"), None, "non-ASCII doesn't panic");
		assert_eq!(parse_color("nope"), None);
		assert_eq!(parse_color(""), None);

		let g = gradient(192, 108, [0, 0, 0], [200, 100, 50]);
		assert_eq!(g.get_pixel(0, 0), &Rgb([0, 0, 0]));
		let end = g.get_pixel(191, 107);
		assert!(end[0] >= 197 && end[1] >= 98, "{end:?}");
		// Pixels on a line perpendicular to the diagonal share a color.
		let mid = g.get_pixel(96, 54)[0];
		assert!((99..=101).contains(&mid), "{mid}");

		let solid = fallback_background("solid", Some("#102030"));
		assert_eq!(solid.dimensions(), (BG_WIDTH, BG_HEIGHT));
		assert!(solid.pixels().all(|p| *p == Rgb([0x10, 0x20, 0x30])));
		let grad = fallback_background("gradient", None);
		assert_eq!(grad.get_pixel(0, 0), &Rgb(DEFAULT_COLOR));
		assert_eq!(grad.get_pixel(BG_WIDTH - 1, BG_HEIGHT - 1), &Rgb(GRADIENT_END_COLOR));
		assert_eq!(fallback_background("pattern", Some("garbage")).get_pixel(0, 0), &Rgb(DEFAULT_COLOR));
	}

	fn jpeg_bytes(w: u32, h: u32) -> Vec<u8> {
		let img = RgbImage::from_fn(w, h, |x, y| Rgb([(x % 256) as u8, (y % 256) as u8, 128]));
		let mut out = Cursor::new(Vec::new());
		DynamicImage::ImageRgb8(img).write_to(&mut out, image::ImageFormat::Jpeg).unwrap();
		out.into_inner()
	}

	#[test]
	fn data_urls_and_mime_sniffing() {
		let png = encode_png(&RgbImage::from_pixel(2, 2, Rgb([1, 2, 3]))).unwrap();
		assert_eq!(sniff_mime(&png), Some("image/png"));
		let url = data_url(&png, "album.jpg");
		assert!(url.starts_with("data:image/png;base64,iVBORw0KGgo"), "content wins over the name: {url}");
		let jpeg = jpeg_bytes(4, 4);
		assert!(data_url(&jpeg, "album.png").starts_with("data:image/jpeg;base64,/9j/"));
		assert_eq!(data_url(b"abc", "album.png"), "data:image/png;base64,YWJj");
		assert_eq!(data_url(b"abc", "background.jpeg"), "data:image/jpeg;base64,YWJj");
		assert_eq!(sniff_mime(b"GIF89a...."), Some("image/gif"));
		assert_eq!(sniff_mime(b"RIFF\0\0\0\0WEBPVP8 "), Some("image/webp"));
		assert_eq!(sniff_mime(b""), None);
	}

	#[test]
	fn downloads_are_validated_and_converted_to_png() {
		let jpeg = jpeg_bytes(60, 40);
		let png = prepare_download(&jpeg, None).unwrap();
		assert_eq!(sniff_mime(&png), Some("image/png"));
		assert_eq!(decode(&png).unwrap().dimensions(), (60, 40));
		// PNGs pass through untouched.
		assert_eq!(prepare_download(&png, None).unwrap(), png);
		let resized = prepare_download(&jpeg, Some((30, 30))).unwrap();
		assert_eq!(decode(&resized).unwrap().dimensions(), (30, 30));
		// Not images / truncated images are rejected instead of being saved.
		assert!(prepare_download(b"<html>not found</html>", None).is_err());
		assert!(prepare_download(&jpeg[..jpeg.len() / 3], None).is_err());
		assert!(prepare_download(&[], None).is_err());
	}

	#[test]
	fn oversized_images_are_refused() {
		// A 54-byte BMP whose header claims 20000x20000 pixels: refused by the limits before any pixel buffer is made.
		let mut bmp = Vec::new();
		bmp.extend_from_slice(b"BM");
		for v in [54u32, 0, 54, 40] {
			bmp.extend_from_slice(&v.to_le_bytes());
		}
		bmp.extend_from_slice(&20_000i32.to_le_bytes());
		bmp.extend_from_slice(&20_000i32.to_le_bytes());
		bmp.extend_from_slice(&1u16.to_le_bytes());
		bmp.extend_from_slice(&24u16.to_le_bytes());
		for v in [0u32, 0, 2835, 2835, 0, 0] {
			bmp.extend_from_slice(&v.to_le_bytes());
		}
		let err = decode(&bmp).unwrap_err();
		assert!(format!("{err:#}").to_lowercase().contains("limit"), "{err:#}");
		assert!(decode(&vec![0u8; MAX_IMAGE_BYTES + 1]).is_err());
	}

	#[test]
	fn blurred_background_is_full_hd() {
		let bg = blurred_background(&jpeg_bytes(64, 64), 20.0).unwrap();
		assert_eq!(bg.dimensions(), (BG_WIDTH, BG_HEIGHT));
		let sharp = blurred_background(&jpeg_bytes(64, 64), 0.0).unwrap();
		assert_eq!(sharp.dimensions(), (BG_WIDTH, BG_HEIGHT));
		assert!(blurred_background(b"garbage", 20.0).is_err());
	}
}
