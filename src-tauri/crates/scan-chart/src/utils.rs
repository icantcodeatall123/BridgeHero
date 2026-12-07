//! Port of `utils.ts`.

use crate::js::{self, is_js_whitespace};

/// Extension of a file, excluding the dot (e.g. "song.ogg" -> "ogg"). `_.last(fileName.split('.'))`
pub fn get_extension(file_name: &str) -> &str {
    file_name.rsplit('.').next().unwrap_or("")
}

/// Basename of a file, excluding the extension (e.g. "song.ogg" -> "song").
pub fn get_basename(file_name: &str) -> &str {
    match file_name.rfind('.') {
        Some(index) => &file_name[..index],
        None => file_name,
    }
}

/// `true` if the list of file name `extensions` appears to be intended as a chart folder.
pub fn appears_to_be_chart_folder(extensions: &[&str]) -> bool {
    let ext: Vec<String> = extensions.iter().map(|e| e.to_lowercase()).collect();
    let contains = |e: &str| ext.iter().any(|x| x == e);
    let contains_notes = contains("chart") || contains("mid");
    let contains_audio = contains("ogg") || contains("mp3") || contains("wav") || contains("opus");
    contains_notes || contains_audio
}

pub fn has_ini_extension(file_name: &str) -> bool {
    get_extension(file_name).to_lowercase() == "ini"
}

pub fn has_ini_name(file_name: &str) -> bool {
    file_name == "song.ini"
}

pub fn has_chart_extension(file_name: &str) -> bool {
    matches!(
        get_extension(file_name).to_lowercase().as_str(),
        "chart" | "mid"
    )
}

pub fn has_chart_name(file_name: &str) -> bool {
    matches!(file_name, "notes.chart" | "notes.mid")
}

pub fn has_audio_extension(file_name: &str) -> bool {
    matches!(
        get_extension(file_name).to_lowercase().as_str(),
        "ogg" | "mp3" | "wav" | "opus"
    )
}

pub fn has_audio_name(file_name: &str) -> bool {
    matches!(
        get_basename(file_name),
        "song"
            | "guitar"
            | "bass"
            | "rhythm"
            | "keys"
            | "vocals"
            | "vocals_1"
            | "vocals_2"
            | "drums"
            | "drums_1"
            | "drums_2"
            | "drums_3"
            | "drums_4"
            | "crowd"
            | "preview"
    ) && matches!(get_extension(file_name), "ogg" | "mp3" | "wav" | "opus")
}

pub fn has_album_name(file_name: &str) -> bool {
    matches!(file_name, "album.jpg" | "album.jpeg" | "album.png")
}

pub fn has_video_name(file_name: &str) -> bool {
    get_basename(file_name) == "video"
        && matches!(
            get_extension(file_name),
            "mp4" | "avi" | "webm" | "vp8" | "ogv" | "mpeg"
        )
}

pub fn has_bad_video_name(file_name: &str) -> bool {
    get_basename(file_name) == "video" && matches!(get_extension(file_name), "mp4" | "avi" | "mpeg")
}

const ALLOWED_TAGS: [&str; 37] = [
    "align",
    "allcaps",
    "alpha",
    "b",
    "br",
    "color",
    "cspace",
    "font",
    "font-weight",
    "gradient",
    "i",
    "indent",
    "line-height",
    "line-indent",
    "link",
    "lowercase",
    "margin",
    "mark",
    "mspace",
    "nobr",
    "noparse",
    "page",
    "pos",
    "rotate",
    "s",
    "size",
    "smallcaps",
    "space",
    "sprite",
    "strikethrough",
    "style",
    "sub",
    "sup",
    "u",
    "uppercase",
    "voffset",
    "width",
];

fn is_ascii_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// If a style tag (`/<\s*\/?\s*(?:#|\btag\b|...)[^>]*>/i`) starts at `chars[start]`, returns the index after it.
fn match_style_tag(chars: &[char], start: usize) -> Option<usize> {
    if chars.get(start) != Some(&'<') {
        return None;
    }
    let mut i = start + 1;
    while chars.get(i).is_some_and(|c| is_js_whitespace(*c)) {
        i += 1;
    }
    if chars.get(i) == Some(&'/') {
        i += 1;
    }
    while chars.get(i).is_some_and(|c| is_js_whitespace(*c)) {
        i += 1;
    }
    let tag_matches = if chars.get(i) == Some(&'#') {
        true
    } else {
        // `\b` before the tag always holds here (the previous char is '<', '/' or whitespace)
        ALLOWED_TAGS.iter().any(|tag| {
            let len = tag.chars().count();
            let candidate = chars.get(i..i + len);
            candidate.is_some_and(|candidate| {
                candidate
                    .iter()
                    .zip(tag.chars())
                    .all(|(a, b)| a.eq_ignore_ascii_case(&b))
            }) && !chars.get(i + len).is_some_and(|c| is_ascii_word(*c))
        })
    };
    if !tag_matches {
        return None;
    }
    // `[^>]*>`: the match ends at the first '>' after the tag start
    let close = chars[i..].iter().position(|c| *c == '>')?;
    Some(i + close + 1)
}

/// `text` with all style tags removed. (e.g. "<color=#AEFFFF>Aren Eternal</color> & Geo" -> "Aren Eternal & Geo")
pub fn remove_style_tags(text: &str) -> String {
    let mut new_text = text.to_string();
    loop {
        let old_text = new_text;
        let chars: Vec<char> = old_text.chars().collect();
        let mut result = String::with_capacity(old_text.len());
        let mut i = 0;
        while i < chars.len() {
            if let Some(end) = match_style_tag(&chars, i) {
                i = end;
            } else {
                result.push(chars[i]);
                i += 1;
            }
        }
        new_text = js::js_trim(&result).to_string();
        if new_text == old_text {
            return new_text;
        }
    }
}

fn pad_start(s: String, length: usize, pad: char) -> String {
    let current = js::utf16_len(&s);
    if current >= length {
        return s;
    }
    let mut padded: String = std::iter::repeat_n(pad, length - current).collect();
    padded.push_str(&s);
    padded
}

/// An string representation of `ms` that looks like HH:MM:SS.mm
pub fn ms_to_exact_time(ms: f64) -> String {
    let seconds = js::lodash_floor((ms / 1000.0) % 60.0, 2);
    let minutes = js::lodash_floor((ms / 1000.0 / 60.0) % 60.0, 0);
    let hours = js::lodash_floor((ms / 1000.0 / 60.0 / 60.0) % 24.0, 0);
    let hours_part = if js::is_truthy(hours) {
        format!("{}:", js::number_to_string(hours))
    } else {
        String::new()
    };
    format!(
        "{hours_part}{}:{}",
        pad_start(js::number_to_string(minutes), 2, '0'),
        pad_start(js::to_fixed(seconds, 2), 5, '0')
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_name_helpers() {
        assert_eq!(get_extension("song.ogg"), "ogg");
        assert_eq!(get_extension("song"), "song");
        assert_eq!(get_extension("a.b.c"), "c");
        assert_eq!(get_extension(""), "");
        assert_eq!(get_basename("a.b.c"), "a.b");
        assert_eq!(get_basename("song"), "song");
        assert!(has_audio_name("song.ogg"));
        assert!(!has_audio_name("Song.ogg"));
        assert!(!has_audio_name("song.OGG"));
        assert!(has_audio_extension("song.OGG"));
        assert!(has_chart_extension("x.MID"));
        assert!(has_video_name("video.webm"));
        assert!(has_bad_video_name("video.mp4"));
    }

    #[test]
    fn removes_style_tags() {
        assert_eq!(
            remove_style_tags("<color=#AEFFFF>Aren Eternal</color> & Geo"),
            "Aren Eternal & Geo"
        );
        assert_eq!(remove_style_tags("<b>Bold</B>"), "Bold");
        assert_eq!(remove_style_tags("< / i >x"), "x");
        assert_eq!(remove_style_tags("<#FF0000>red"), "red");
        assert_eq!(remove_style_tags("<bold>not a tag"), "<bold>not a tag");
        assert_eq!(remove_style_tags("<font-weight=700>w</font>"), "w");
        assert_eq!(remove_style_tags("a <b no close"), "a <b no close");
        assert_eq!(remove_style_tags("<<b>b>x"), "x");
        assert_eq!(remove_style_tags("  spaced  "), "spaced");
    }

    #[test]
    fn formats_exact_time() {
        assert_eq!(ms_to_exact_time(0.0), "00:00.00");
        assert_eq!(ms_to_exact_time(7680.0), "00:07.68");
        assert_eq!(ms_to_exact_time(61_234.5), "01:01.23");
        assert_eq!(ms_to_exact_time(3_723_456.0), "1:02:03.45");
    }
}
