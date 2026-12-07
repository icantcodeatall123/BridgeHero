//! Port of `image/image-scanner.ts`.
//!
//! The JS uses `exifreader`'s `load()` and reads `ImageHeight || 'Image Height'` and
//! `ImageWidth || 'Image Width'` from the flat tag object. This module reproduces how exifreader
//! (v4.57) produces those four tags for the formats album art realistically uses:
//! - JPEG: `Image Height/Width` from the last SOF0 segment (else the last SOF2), `ImageWidth` from the
//!   Exif IFD0/Exif sub-IFD (tag 0x0100), and `ImageWidth`/`ImageHeight` from XMP (any namespace);
//! - PNG: `Image Height/Width` from the last IHDR chunk, Exif from an `eXIf` chunk, XMP from `iTXt`;
//! - WebP: `ImageWidth`/`ImageHeight` from the VP8X chunk (which wins over Exif/XMP);
//! - GIF: `Image Height/Width` from the logical screen descriptor.
//!
//! TIFF and XMP sidecar files never produce an image height, so they are reported as unparsable,
//! like the JS. HEIC/AVIF/JPEG XL dimensions are not extracted (see the crate README).

use crate::interfaces::{ChartFile, FolderIssue, FolderIssueType};
use crate::js;
use crate::utils::has_album_name;

pub(crate) struct ScannedImage {
    pub album_buffer: Option<Vec<u8>>,
    pub folder_issues: Vec<FolderIssue>,
}

/// `scanImage`
pub(crate) fn scan_image(files: &[ChartFile]) -> ScannedImage {
    let mut folder_issues = Vec::new();

    let mut album_count = 0;
    let mut last_album_data: Option<&[u8]> = None;
    for file in files {
        if has_album_name(&file.file_name) {
            album_count += 1;
            last_album_data = Some(&file.data);
        }
    }
    if album_count > 1 {
        folder_issues.push(FolderIssue {
            folder_issue: FolderIssueType::MultipleAlbumArt,
            description: "This chart has multiple album art files.".to_string(),
        });
    }
    let Some(album_data) = last_album_data else {
        folder_issues.push(FolderIssue {
            folder_issue: FolderIssueType::NoAlbumArt,
            description: "This chart doesn't have album art.".to_string(),
        });
        return ScannedImage {
            album_buffer: None,
            folder_issues,
        };
    };

    match image_height_width(album_data) {
        Some(height_width) => {
            if height_width != "500x500" && height_width != "512x512" {
                folder_issues.push(FolderIssue {
                    folder_issue: FolderIssueType::AlbumArtSize,
                    description: format!(
                        "This chart's album art is {height_width}, and should be 512x512."
                    ),
                });
            }
            ScannedImage {
                album_buffer: Some(album_data.to_vec()),
                folder_issues,
            }
        }
        None => {
            folder_issues.push(FolderIssue {
                folder_issue: FolderIssueType::BadAlbumArt,
                description: "This chart's album art couldn't be parsed.".to_string(),
            });
            ScannedImage {
                album_buffer: None,
                folder_issues,
            }
        }
    }
}

/// An exifreader tag value, as far as `${tag.value}` is concerned.
#[derive(Debug, Clone, PartialEq)]
enum TagValue {
    Number(f64),
    Text(String),
}

impl TagValue {
    fn to_js_string(&self) -> String {
        match self {
            TagValue::Number(n) => js::number_to_string(*n),
            TagValue::Text(s) => s.clone(),
        }
    }
}

/// The four tags scan-chart reads, after exifreader's flat merge.
#[derive(Debug, Default)]
struct DimensionTags {
    image_height: Option<TagValue>,
    image_width: Option<TagValue>,
    file_image_height: Option<TagValue>,
    file_image_width: Option<TagValue>,
}

/// `${height.value}x${width.value}`, or `None` where the JS throws (unsupported format or a missing tag).
pub(crate) fn image_height_width(data: &[u8]) -> Option<String> {
    let tags = read_dimension_tags(data)?;
    let height = tags.image_height.or(tags.file_image_height)?;
    let width = tags.image_width.or(tags.file_image_width)?;
    Some(format!(
        "{}x{}",
        height.to_js_string(),
        width.to_js_string()
    ))
}

fn u16_be(data: &[u8], offset: usize) -> Option<u16> {
    Some(u16::from_be_bytes([
        *data.get(offset)?,
        *data.get(offset.checked_add(1)?)?,
    ]))
}

fn u32_be(data: &[u8], offset: usize) -> Option<u32> {
    let bytes = data.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn u32_le(data: &[u8], offset: usize) -> Option<u32> {
    let bytes = data.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

/// `getStringFromDataView`: compares up to `expected.len()` bytes (fewer at the end of the buffer).
fn bytes_equal_at(data: &[u8], offset: usize, expected: &[u8]) -> bool {
    let end = offset.saturating_add(expected.len()).min(data.len());
    data.get(offset..end) == Some(expected)
}

/// Returns `None` if exifreader would throw "Invalid image format".
fn read_dimension_tags(data: &[u8]) -> Option<DimensionTags> {
    if is_tiff(data) {
        // Only Exif tags; there is never an image height
        return Some(DimensionTags::default());
    }
    if data.len() >= 2 && u16_be(data, 0) == Some(0xffd8) {
        return Some(read_jpeg(data));
    }
    if bytes_equal_at(data, 0, b"\x89PNG\r\n\x1a\n") {
        return Some(read_png(data));
    }
    if is_iso_bmff_image(data) || is_jxl(data) {
        // Not supported by this port
        return None;
    }
    if bytes_equal_at(data, 0, b"RIFF") && bytes_equal_at(data, 8, b"WEBP") {
        return Some(read_webp(data));
    }
    if bytes_equal_at(data, 0, b"GIF87a") || bytes_equal_at(data, 0, b"GIF89a") {
        return Some(read_gif(data));
    }
    if bytes_equal_at(data, 0, b"<?xpacket begin") {
        // A standalone XMP file; treated like TIFF (no file dimensions)
        let mut tags = DimensionTags::default();
        apply_xmp(&mut tags, data);
        return Some(tags);
    }
    None
}

fn is_tiff(data: &[u8]) -> bool {
    if data.len() < 4 {
        return false;
    }
    let little_endian = u16_be(data, 0) == Some(0x4949);
    let id = if little_endian {
        u16::from_le_bytes([data[2], data[3]])
    } else {
        u16::from_be_bytes([data[2], data[3]])
    };
    id == 0x002a
}

fn is_iso_bmff_image(data: &[u8]) -> bool {
    // `ftyp` box with a HEIC/AVIF major brand
    const BRANDS: [&[u8; 4]; 10] = [
        b"heic", b"heix", b"hevc", b"hevx", b"heim", b"heis", b"hevm", b"hevs", b"mif1", b"avif",
    ];
    bytes_equal_at(data, 4, b"ftyp")
        && data.len() >= 12
        && BRANDS.iter().any(|brand| data[8..12] == brand[..])
}

fn is_jxl(data: &[u8]) -> bool {
    bytes_equal_at(
        data,
        0,
        &[
            0x00, 0x00, 0x00, 0x0c, b'J', b'X', b'L', b' ', 0x0d, 0x0a, 0x87, 0x0a,
        ],
    ) && data.len() >= 12
        || (data.len() >= 2 && data[0] == 0xff && data[1] == 0x0a)
}

fn read_jpeg(data: &[u8]) -> DimensionTags {
    let mut tags = DimensionTags::default();
    let mut position = 2usize;
    let mut sof0_data_offset: Option<usize> = None;
    let mut file_data_offset: Option<usize> = None;
    let mut exif_tiff_header_offset: Option<usize> = None;
    let mut xmp_chunks: Vec<(usize, usize)> = Vec::new();

    const XMP_ID: &[u8] = b"http://ns.adobe.com/xap/1.0/\x00";
    const XMP_EXTENDED_ID: &[u8] = b"http://ns.adobe.com/xmp/extension/\x00";

    while position + 4 + 5 <= data.len() {
        let Some(marker) = u16_be(data, position) else {
            break;
        };
        let field_length = || usize::from(u16_be(data, position + 2).unwrap_or(0));
        let field_length = match marker {
            0xffc0 => {
                sof0_data_offset = Some(position + 2);
                file_data_offset = Some(position + 2);
                field_length()
            }
            0xffc2 => {
                if sof0_data_offset.is_none() {
                    file_data_offset = Some(position + 2);
                }
                field_length()
            }
            0xffe1
                if bytes_equal_at(data, position + 4, b"Exif")
                    && data.get(position + 8) == Some(&0) =>
            {
                // exifreader scores multiple Exif segments; the first one is used here
                exif_tiff_header_offset.get_or_insert(position + 10);
                field_length()
            }
            0xffe1 if bytes_equal_at(data, position + 4, XMP_ID) => {
                let length = field_length();
                xmp_chunks.push((position + 33, length.saturating_sub(31)));
                length
            }
            0xffe1 if bytes_equal_at(data, position + 4, XMP_EXTENDED_ID) => {
                let length = field_length();
                xmp_chunks.push((position + 79, length.saturating_sub(77)));
                length
            }
            0xffe0..=0xffef | 0xfffe | 0xffc4 | 0xffdb | 0xffdd | 0xffda => field_length(),
            0xffff => {
                // Fill byte
                position += 1;
                continue;
            }
            _ => break,
        };
        position += 2 + field_length;
    }

    if let Some(offset) = file_data_offset {
        // `Math.min(declared segment length, bytes present)`
        let length =
            usize::from(u16_be(data, offset).unwrap_or(0)).min(data.len().saturating_sub(offset));
        if 3 + 2 <= length {
            tags.file_image_height =
                u16_be(data, offset + 3).map(|v| TagValue::Number(f64::from(v)));
        }
        if 5 + 2 <= length {
            tags.file_image_width =
                u16_be(data, offset + 5).map(|v| TagValue::Number(f64::from(v)));
        }
    }
    if let Some(offset) = exif_tiff_header_offset {
        apply_exif(&mut tags, data, offset);
    }
    if !xmp_chunks.is_empty() {
        let mut xmp = Vec::new();
        for (offset, length) in xmp_chunks {
            let end = offset.saturating_add(length).min(data.len());
            if let Some(chunk) = data.get(offset..end) {
                xmp.extend_from_slice(chunk);
            }
        }
        apply_xmp(&mut tags, &xmp);
    }
    tags
}

fn read_png(data: &[u8]) -> DimensionTags {
    let mut tags = DimensionTags::default();
    let mut offset = 8usize;
    let mut ihdr: Option<(usize, u32)> = None;
    let mut exif_offset: Option<usize> = None;
    let mut xmp: Option<(usize, usize)> = None;

    while offset + 8 <= data.len() {
        let Some(chunk_length) = u32_be(data, offset) else {
            break;
        };
        let chunk_type = data.get(offset + 4..offset + 8).unwrap_or(&[]);
        let data_offset = offset + 8;
        match chunk_type {
            b"IHDR" => ihdr = Some((data_offset, chunk_length)),
            b"eXIf" => exif_offset = Some(data_offset),
            b"iTXt" if bytes_equal_at(data, data_offset, b"XML:com.adobe.xmp\x00") => {
                // Skip the compression flag and method, then the language tag and translated keyword
                let mut position = data_offset + 18 + 2;
                let mut nulls = 0;
                while nulls < 2 && position < data.len() {
                    if data[position] == 0 {
                        nulls += 1;
                    }
                    position += 1;
                }
                if nulls == 2 {
                    let length = (chunk_length as usize).saturating_sub(position - data_offset);
                    xmp = Some((position, length));
                }
            }
            _ => {}
        }
        match offset.checked_add(chunk_length as usize + 12) {
            Some(next) => offset = next,
            None => break,
        }
    }

    if let Some((data_offset, chunk_length)) = ihdr {
        let data_end = data_offset
            .saturating_add(chunk_length as usize)
            .min(data.len());
        if data_offset + 4 <= data_end {
            tags.file_image_width =
                u32_be(data, data_offset).map(|v| TagValue::Number(f64::from(v)));
        }
        if data_offset + 8 <= data_end {
            tags.file_image_height =
                u32_be(data, data_offset + 4).map(|v| TagValue::Number(f64::from(v)));
        }
    }
    if let Some(offset) = exif_offset {
        apply_exif(&mut tags, data, offset);
    }
    if let Some((offset, length)) = xmp {
        let end = offset.saturating_add(length).min(data.len());
        if let Some(packet) = data.get(offset..end) {
            apply_xmp(&mut tags, packet);
        }
    }
    tags
}

fn read_webp(data: &[u8]) -> DimensionTags {
    let mut tags = DimensionTags::default();
    let mut offset = 12usize;
    let mut exif_offset: Option<usize> = None;
    let mut xmp: Option<(usize, usize)> = None;
    let mut vp8x_offset: Option<usize> = None;

    while offset + 8 < data.len() {
        let Some(chunk_size) = u32_le(data, offset + 4) else {
            break;
        };
        match data.get(offset..offset + 4).unwrap_or(&[]) {
            b"EXIF" => {
                exif_offset = Some(if bytes_equal_at(data, offset + 8, b"Exif\x00\x00") {
                    offset + 14
                } else {
                    offset + 8
                });
            }
            b"XMP " => xmp = Some((offset + 8, chunk_size as usize)),
            b"VP8X" => vp8x_offset = Some(offset + 8),
            _ => {}
        }
        let padded = chunk_size as usize + (chunk_size as usize % 2);
        match offset.checked_add(8 + padded) {
            Some(next) => offset = next,
            None => break,
        }
    }

    if let Some(offset) = exif_offset {
        apply_exif(&mut tags, data, offset);
    }
    if let Some((offset, length)) = xmp {
        let end = offset.saturating_add(length).min(data.len());
        if let Some(packet) = data.get(offset..end) {
            apply_xmp(&mut tags, packet);
        }
    }
    // The riff block merges after Exif and XMP, so its values win
    if let Some(offset) = vp8x_offset
        && offset + 10 <= data.len()
    {
        let three_bytes = |at: usize| {
            f64::from(data[at])
                + 256.0 * f64::from(data[at + 1])
                + 65536.0 * f64::from(data[at + 2])
                + 1.0
        };
        tags.image_width = Some(TagValue::Number(three_bytes(offset + 4)));
        tags.image_height = Some(TagValue::Number(three_bytes(offset + 7)));
    }
    tags
}

fn read_gif(data: &[u8]) -> DimensionTags {
    let le16 = |at: usize| {
        data.get(at..at + 2)
            .map(|b| TagValue::Number(f64::from(u16::from_le_bytes([b[0], b[1]]))))
    };
    DimensionTags {
        file_image_width: le16(6),
        file_image_height: le16(8),
        ..Default::default()
    }
}

/// Reads tag 0x0100 (`ImageWidth`) from the 0th IFD and the Exif sub-IFD (which wins), like exifreader.
fn apply_exif(tags: &mut DimensionTags, data: &[u8], tiff_header_offset: usize) {
    let Some(byte_order) = u16_be(data, tiff_header_offset) else {
        return;
    };
    let little_endian = match byte_order {
        0x4949 => true,
        0x4d4d => false,
        _ => return, // exifreader throws, and the Exif block is skipped
    };
    let read_u16 = |at: usize| -> Option<u16> {
        let b = data.get(at..at.checked_add(2)?)?;
        Some(if little_endian {
            u16::from_le_bytes([b[0], b[1]])
        } else {
            u16::from_be_bytes([b[0], b[1]])
        })
    };
    let read_u32 = |at: usize| -> Option<u32> {
        if little_endian {
            u32_le(data, at)
        } else {
            u32_be(data, at)
        }
    };

    let mut entries_remaining = (data.len() / 12) * 4;
    let mut read_ifd = |ifd_offset: usize, image_width: &mut Option<TagValue>| -> Option<u32> {
        let number_of_fields = read_u16(ifd_offset).unwrap_or(0);
        let mut offset = ifd_offset + 2;
        let mut exif_pointer = None;
        for _ in 0..number_of_fields {
            if offset + 12 > data.len() || entries_remaining == 0 {
                break;
            }
            entries_remaining -= 1;
            let tag_code = read_u16(offset)?;
            let tag_type = read_u16(offset + 2)?;
            let tag_count = read_u32(offset + 4)?;
            if tag_code == 0x0100 {
                if let Some(value) = read_exif_value(
                    data,
                    tiff_header_offset,
                    offset,
                    tag_type,
                    tag_count,
                    little_endian,
                ) {
                    *image_width = Some(value);
                }
            } else if tag_code == 0x8769
                && let Some(TagValue::Number(pointer)) = read_exif_value(
                    data,
                    tiff_header_offset,
                    offset,
                    tag_type,
                    tag_count,
                    little_endian,
                )
                && pointer >= 8.0
                && pointer.fract() == 0.0
            {
                exif_pointer = Some(pointer as u32);
            }
            offset += 12;
        }
        exif_pointer
    };

    let ifd0_offset_position = tiff_header_offset + 4;
    let Some(ifd0_offset) = read_u32(ifd0_offset_position) else {
        return;
    };
    if ifd0_offset < 8 {
        return;
    }
    let mut image_width = None;
    let exif_pointer = read_ifd(tiff_header_offset + ifd0_offset as usize, &mut image_width);
    if let Some(pointer) = exif_pointer {
        read_ifd(tiff_header_offset + pointer as usize, &mut image_width);
    }
    if image_width.is_some() {
        tags.image_width = image_width;
    }
}

/// An Exif tag value as exifreader decodes it (only the parts that matter for `${value}`).
fn read_exif_value(
    data: &[u8],
    origin: usize,
    entry: usize,
    tag_type: u16,
    count: u32,
    little_endian: bool,
) -> Option<TagValue> {
    let type_size: usize = match tag_type {
        1 | 2 | 6 | 7 | 129 => 1,
        3 | 8 => 2,
        4 | 9 | 11 | 13 => 4,
        5 | 10 | 12 => 8,
        _ => return None, // unknown types are skipped
    };
    let count = count as usize;
    let total = type_size.checked_mul(count)?;
    let value_offset = if total <= 4 {
        entry + 8
    } else {
        let pointer = if little_endian {
            u32_le(data, entry + 8)?
        } else {
            u32_be(data, entry + 8)?
        } as usize;
        let start = origin.checked_add(pointer)?;
        if start.checked_add(total)? > data.len() {
            return Some(TagValue::Text("<faulty value>".to_string()));
        }
        start
    };
    let bytes = data.get(value_offset..value_offset.checked_add(total)?)?;

    if tag_type == 2 || tag_type == 129 {
        // Null-separated strings; `${[...]}` joins them with commas (holes become empty strings)
        let parts: Vec<String> = bytes
            .split(|b| *b == 0)
            .map(|s| String::from_utf8_lossy(s).into_owned())
            .collect();
        let mut parts = parts;
        if bytes.last() == Some(&0) || bytes.is_empty() {
            parts.pop();
        }
        return Some(TagValue::Text(parts.join(",")));
    }

    let read = |at: usize, size: usize| -> f64 {
        let b = &bytes[at..at + size];
        match (tag_type, size) {
            (1 | 7, 1) => f64::from(b[0]),
            (6, 1) => f64::from(b[0] as i8),
            (3, 2) | (8, 2) => {
                let v = if little_endian {
                    u16::from_le_bytes([b[0], b[1]])
                } else {
                    u16::from_be_bytes([b[0], b[1]])
                };
                if tag_type == 8 {
                    f64::from(v as i16)
                } else {
                    f64::from(v)
                }
            }
            (4 | 9 | 11 | 13, 4) => {
                let raw = [b[0], b[1], b[2], b[3]];
                let v = if little_endian {
                    u32::from_le_bytes(raw)
                } else {
                    u32::from_be_bytes(raw)
                };
                match tag_type {
                    9 => f64::from(v as i32),
                    11 => f64::from(f32::from_bits(v)),
                    _ => f64::from(v),
                }
            }
            (12, 8) => {
                let raw: [u8; 8] = [b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]];
                f64::from_bits(if little_endian {
                    u64::from_le_bytes(raw)
                } else {
                    u64::from_be_bytes(raw)
                })
            }
            _ => f64::NAN,
        }
    };
    let element = |index: usize| -> String {
        let at = index * type_size;
        if tag_type == 5 || tag_type == 10 {
            // [numerator, denominator]
            let half = |o: usize| {
                let raw = [bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]];
                let v = if little_endian {
                    u32::from_le_bytes(raw)
                } else {
                    u32::from_be_bytes(raw)
                };
                if tag_type == 10 {
                    f64::from(v as i32)
                } else {
                    f64::from(v)
                }
            };
            format!(
                "{},{}",
                js::number_to_string(half(at)),
                js::number_to_string(half(at + 4))
            )
        } else {
            js::number_to_string(read(at, type_size))
        }
    };

    if count == 1 && tag_type != 5 && tag_type != 10 {
        return Some(TagValue::Number(read(0, type_size)));
    }
    Some(TagValue::Text(
        (0..count).map(element).collect::<Vec<_>>().join(","),
    ))
}

/// Finds `ImageWidth`/`ImageHeight` properties (any namespace prefix) in an XMP packet, as attributes or
/// simple elements. Later occurrences win, like exifreader's tag assignment.
fn apply_xmp(tags: &mut DimensionTags, packet: &[u8]) {
    let text = String::from_utf8_lossy(packet);
    for (name, slot) in [("ImageWidth", 0), ("ImageHeight", 1)] {
        if let Some(value) = find_xmp_property(&text, name) {
            let value = Some(TagValue::Text(value));
            if slot == 0 {
                tags.image_width = value;
            } else {
                tags.image_height = value;
            }
        }
    }
}

/// Decodes the predefined XML entities and numeric character references (as the XML parser does).
fn decode_xml_entities(value: &str) -> String {
    let mut result = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(amp) = rest.find('&') {
        result.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        let decoded = after.find(';').and_then(|semicolon| {
            let entity = &after[..semicolon];
            let c = match entity {
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "amp" => Some('&'),
                _ => entity
                    .strip_prefix("#x")
                    .or_else(|| entity.strip_prefix("#X"))
                    .map(|hex| u32::from_str_radix(hex, 16))
                    .or_else(|| entity.strip_prefix('#').map(str::parse::<u32>))
                    .and_then(Result::ok)
                    .and_then(char::from_u32),
            };
            c.map(|c| (c, semicolon))
        });
        match decoded {
            Some((c, semicolon)) => {
                result.push(c);
                rest = &after[semicolon + 1..];
            }
            None => {
                result.push('&');
                rest = after;
            }
        }
    }
    result.push_str(rest);
    result
}

fn find_xmp_property(text: &str, local_name: &str) -> Option<String> {
    let mut found: Option<(usize, String)> = None;
    let mut search_from = 0;
    let needle = format!(":{local_name}");
    while let Some(relative) = text[search_from..].find(&needle) {
        let start = search_from + relative;
        let after = start + needle.len();
        search_from = after;
        // The prefix must be an XML name directly before the colon
        let prefix_start = text[..start]
            .rfind(|c: char| !(c.is_alphanumeric() || c == '_' || c == '-' || c == '.'))
            .map_or(0, |i| i + 1);
        if prefix_start == start {
            continue;
        }
        let rest = &text[after..];
        let before = text[..prefix_start].chars().next_back();
        if before == Some('<') {
            // Element form: <prefix:Name ...>value</prefix:Name>
            let Some(tag_end) = rest.find('>') else {
                continue;
            };
            if rest[..tag_end].ends_with('/')
                || !rest[..tag_end]
                    .chars()
                    .next()
                    .is_none_or(char::is_whitespace)
            {
                continue;
            }
            let content = &rest[tag_end + 1..];
            let close = format!("</{}{}>", &text[prefix_start..start], needle);
            if let Some(close_index) = content.find(&close)
                && !content[..close_index].contains('<')
            {
                found = Some((start, decode_xml_entities(&content[..close_index])));
            }
        } else if before.is_some_and(char::is_whitespace) {
            // Attribute form: prefix:Name="value"
            let rest = rest.trim_start();
            let Some(rest) = rest.strip_prefix('=') else {
                continue;
            };
            let rest = rest.trim_start();
            let Some(quote) = rest.chars().next().filter(|c| *c == '"' || *c == '\'') else {
                continue;
            };
            if let Some(end) = rest[1..].find(quote) {
                found = Some((start, decode_xml_entities(&rest[1..1 + end])));
            }
        }
    }
    found.map(|(_, value)| value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn segment(marker: u16, payload: &[u8]) -> Vec<u8> {
        let mut bytes = marker.to_be_bytes().to_vec();
        bytes.extend_from_slice(&((payload.len() + 2) as u16).to_be_bytes());
        bytes.extend_from_slice(payload);
        bytes
    }

    fn jpeg(extra: &[Vec<u8>], height: u16, width: u16) -> Vec<u8> {
        let mut bytes = vec![0xff, 0xd8];
        for segment in extra {
            bytes.extend_from_slice(segment);
        }
        let mut sof = vec![8];
        sof.extend_from_slice(&height.to_be_bytes());
        sof.extend_from_slice(&width.to_be_bytes());
        sof.extend_from_slice(&[3, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1]);
        bytes.extend(segment(0xffc0, &sof));
        bytes.extend(segment(0xffda, &[1, 2, 3]));
        bytes.extend_from_slice(&[0; 10]);
        bytes.extend_from_slice(&[0xff, 0xd9]);
        bytes
    }

    #[test]
    fn reads_jpeg_dimensions() {
        assert_eq!(
            image_height_width(&jpeg(&[], 500, 500)).as_deref(),
            Some("500x500")
        );
        assert_eq!(
            image_height_width(&jpeg(&[], 300, 400)).as_deref(),
            Some("300x400")
        );
    }

    #[test]
    fn xmp_overrides_jpeg_dimensions() {
        let mut xmp = b"http://ns.adobe.com/xap/1.0/\x00".to_vec();
        xmp.extend_from_slice(
            b"<x:xmpmeta><rdf:RDF><rdf:Description tiff:ImageWidth=\"777\"><tiff:ImageHeight>888</tiff:ImageHeight></rdf:Description></rdf:RDF></x:xmpmeta>",
        );
        assert_eq!(
            image_height_width(&jpeg(&[segment(0xffe1, &xmp)], 500, 500)).as_deref(),
            Some("888x777")
        );
    }

    #[test]
    fn exif_image_width_overrides_sof_width() {
        // Little-endian TIFF header, IFD0 with one SHORT ImageWidth = 640
        let mut exif = b"Exif\x00\x00II\x2a\x00\x08\x00\x00\x00".to_vec();
        exif.extend_from_slice(&1u16.to_le_bytes());
        exif.extend_from_slice(&0x0100u16.to_le_bytes());
        exif.extend_from_slice(&3u16.to_le_bytes());
        exif.extend_from_slice(&1u32.to_le_bytes());
        exif.extend_from_slice(&[0x80, 0x02, 0, 0]);
        exif.extend_from_slice(&0u32.to_le_bytes());
        assert_eq!(
            image_height_width(&jpeg(&[segment(0xffe1, &exif)], 500, 500)).as_deref(),
            Some("500x640")
        );
    }

    #[test]
    fn reads_png_gif_and_webp_dimensions() {
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        png.extend_from_slice(&13u32.to_be_bytes());
        png.extend_from_slice(b"IHDR");
        png.extend_from_slice(&512u32.to_be_bytes());
        png.extend_from_slice(&256u32.to_be_bytes());
        png.extend_from_slice(&[8, 2, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(image_height_width(&png).as_deref(), Some("256x512"));

        let gif = b"GIF89a\x00\x02\xf4\x01\x00\x00\x00";
        assert_eq!(image_height_width(gif).as_deref(), Some("500x512"));

        let mut webp = b"RIFF\x00\x00\x00\x00WEBPVP8X".to_vec();
        webp.extend_from_slice(&10u32.to_le_bytes());
        webp.extend_from_slice(&[0, 0, 0, 0, 0xff, 0x01, 0x00, 0xf3, 0x01, 0x00]);
        webp.extend_from_slice(&[0; 4]);
        assert_eq!(image_height_width(&webp).as_deref(), Some("500x512"));
    }

    #[test]
    fn unparsable_images() {
        assert_eq!(image_height_width(b"not an image"), None);
        assert_eq!(
            image_height_width(b"II\x2a\x00\x08\x00\x00\x00\x00\x00"),
            None
        );
        assert_eq!(image_height_width(&[0xff, 0xd8]), None);
        // VP8 (lossy, no VP8X) WebP has no dimension tags in exifreader
        assert_eq!(
            image_height_width(b"RIFF\x00\x00\x00\x00WEBPVP8 \x04\x00\x00\x00abcd"),
            None
        );
    }

    #[test]
    fn decodes_xml_entities() {
        assert_eq!(
            decode_xml_entities("a&amp;lt;b&#x31;&#50;&bogus;&"),
            "a&lt;b12&bogus;&"
        );
        assert_eq!(
            find_xmp_property("<a:x a:ImageWidth='5&#48;0'/>", "ImageWidth").as_deref(),
            Some("500")
        );
        assert_eq!(
            find_xmp_property("<a:ImageWidthX>1</a:ImageWidthX>", "ImageWidth"),
            None
        );
    }
}
