//! Helpers that reproduce the exact semantics of the JavaScript (and lodash) built-ins the original
//! library relies on: number formatting and parsing, rounding, whitespace trimming, text decoding,
//! UTF-16 string ordering, and `_.truncate`.

use std::cmp::Ordering;

/// `true` if `c` is matched by JS `\s` / removed by `String.prototype.trim` (WhiteSpace + LineTerminator).
pub fn is_js_whitespace(c: char) -> bool {
    matches!(
        c,
        '\u{0009}'
            | '\u{000A}'
            | '\u{000B}'
            | '\u{000C}'
            | '\u{000D}'
            | '\u{0020}'
            | '\u{00A0}'
            | '\u{1680}'
            | '\u{2000}'
            ..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
    )
}

/// `true` if `c` is a JS regex line terminator (not matched by `.` without the `s` flag).
pub fn is_js_line_terminator(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// The character class used in place of JS `\s` inside `regex` patterns.
pub const JS_WS_CLASS: &str = r"\t\n\x0B\x0C\r \u{A0}\u{1680}\u{2000}-\u{200A}\u{2028}\u{2029}\u{202F}\u{205F}\u{3000}\u{FEFF}";
/// The character class used in place of JS `.` (without the `s` flag) inside `regex` patterns.
pub const JS_DOT: &str = r"[^\n\r\u{2028}\u{2029}]";

/// `String.prototype.trim`
pub fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_whitespace)
}

/// `String.prototype.trimStart`
pub fn js_trim_start(s: &str) -> &str {
    s.trim_start_matches(is_js_whitespace)
}

/// The number of UTF-16 code units in `s` (JS `string.length`).
pub fn utf16_len(s: &str) -> usize {
    s.chars().map(char::len_utf16).sum()
}

/// Compares two strings the way JS `<`/`>` (and `Array.prototype.sort`) do: by UTF-16 code units.
pub fn cmp_utf16(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// `String.prototype.slice(start)` on UTF-16 code units. A surrogate pair split by `start` becomes U+FFFD
/// (JS would keep a lone surrogate, which cannot be represented in a Rust `String`).
pub fn utf16_slice_from(s: &str, start: usize) -> String {
    let units: Vec<u16> = s.encode_utf16().collect();
    if start >= units.len() {
        return String::new();
    }
    String::from_utf16_lossy(&units[start..])
}

/// `Number.prototype.toString()` (also used by template literals and string concatenation).
pub fn number_to_string(x: f64) -> String {
    let mut buffer = ryu_js::Buffer::new();
    buffer.format(x).to_string()
}

/// lodash's `toString` for numbers: like `number_to_string`, but `-0` becomes `"-0"`.
pub fn lodash_number_to_string(x: f64) -> String {
    if x == 0.0 && x.is_sign_negative() {
        "-0".to_string()
    } else {
        number_to_string(x)
    }
}

/// `Math.round`: rounds to the nearest integer, with ties rounded towards +Infinity.
pub fn math_round(x: f64) -> f64 {
    if !x.is_finite() || x == 0.0 {
        return x;
    }
    let floor = x.floor();
    let result = if x - floor >= 0.5 { floor + 1.0 } else { floor };
    if result == 0.0 && x < 0.0 {
        -0.0
    } else {
        result
    }
}

/// `Number.isInteger`
pub fn is_integer(x: f64) -> bool {
    x.is_finite() && x.trunc() == x
}

fn lodash_create_round(x: f64, precision: i32, func: fn(f64) -> f64) -> f64 {
    if precision != 0 && x.is_finite() {
        // Shift with exponential notation to avoid floating-point issues (exactly like lodash does)
        let shifted = shift_exponent(&lodash_number_to_string(x), precision);
        let value = func(js_string_to_number(&shifted));
        let unshifted = shift_exponent(&lodash_number_to_string(value), -precision);
        return js_string_to_number(&unshifted);
    }
    func(x)
}

/// `(str + 'e').split('e')` → `pair[0] + 'e' + (+pair[1] + shift)`
fn shift_exponent(number_string: &str, shift: i32) -> String {
    let (mantissa, exponent) = match number_string.split_once('e') {
        Some((mantissa, exponent)) => (mantissa, exponent),
        None => (number_string, ""),
    };
    let exponent = js_string_to_number(exponent) + f64::from(shift);
    format!("{mantissa}e{}", number_to_string(exponent))
}

/// lodash `_.round(x, precision)`
pub fn lodash_round(x: f64, precision: i32) -> f64 {
    lodash_create_round(x, precision, math_round)
}

/// lodash `_.floor(x, precision)`
pub fn lodash_floor(x: f64, precision: i32) -> f64 {
    lodash_create_round(x, precision, f64::floor)
}

/// `Number.prototype.toFixed(digits)`
pub fn to_fixed(x: f64, digits: usize) -> String {
    if x.is_nan() {
        return "NaN".to_string();
    }
    if x.abs() >= 1e21 {
        return number_to_string(x);
    }
    let negative = x < 0.0;
    let x = x.abs();
    // Rust prints the exact decimal expansion when the precision covers every digit of the binary value
    let exact = format!("{:.*}", digits + 1100, x);
    let (int_part, frac_part) = exact.split_once('.').unwrap_or((exact.as_str(), ""));
    let mut digit_chars: Vec<u8> = int_part
        .bytes()
        .chain(frac_part.bytes().take(digits))
        .collect();
    // Ties pick the larger n, so round half up on the exact expansion
    if frac_part.as_bytes().get(digits).is_some_and(|d| *d >= b'5') {
        let mut i = digit_chars.len();
        loop {
            if i == 0 {
                digit_chars.insert(0, b'1');
                break;
            }
            i -= 1;
            if digit_chars[i] == b'9' {
                digit_chars[i] = b'0';
            } else {
                digit_chars[i] += 1;
                break;
            }
        }
    }
    let mut m: String = digit_chars.iter().map(|b| char::from(*b)).collect();
    // Strip leading zeros of the integer part (keep at least one digit before the decimal point)
    let int_len = m.len() - digits;
    let leading_zeros = m[..int_len]
        .bytes()
        .take_while(|b| *b == b'0')
        .count()
        .min(int_len.saturating_sub(1));
    m.drain(..leading_zeros);
    let int_len = m.len() - digits;
    let result = if digits == 0 {
        m
    } else {
        format!("{}.{}", &m[..int_len], &m[int_len..])
    };
    if negative {
        format!("-{result}")
    } else {
        result
    }
}

/// `ToInt32` (used by `DataView.setInt32`, `<<`, `|`, ...)
pub fn to_int32(x: f64) -> i32 {
    to_uint32(x) as i32
}

/// `ToUint32` (used by `DataView.setUint32`)
pub fn to_uint32(x: f64) -> u32 {
    if !x.is_finite() {
        return 0;
    }
    let modulo = x.trunc().rem_euclid(4_294_967_296.0);
    modulo as u32
}

fn parse_digits_radix(digits: &str, radix: u32) -> f64 {
    if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
        return f64::NAN;
    }
    match u128::from_str_radix(digits, radix) {
        Ok(value) => value as f64,
        Err(_) => digits.chars().fold(0.0, |acc, c| {
            acc * f64::from(radix) + f64::from(c.to_digit(radix).unwrap_or(0))
        }),
    }
}

/// Scans the longest prefix of `s` that is a `StrUnsignedDecimalLiteral` (after an optional sign).
/// Returns the canonical (Rust-parseable) form and the number of bytes consumed.
fn scan_decimal_literal(s: &str) -> Option<(String, usize)> {
    let bytes = s.as_bytes();
    let mut i = 0;
    let mut sign = "";
    if let Some(&c) = bytes.first()
        && (c == b'+' || c == b'-')
    {
        if c == b'-' {
            sign = "-";
        }
        i += 1;
    }
    if s[i..].starts_with("Infinity") {
        return Some((format!("{sign}inf"), i + "Infinity".len()));
    }
    let int_start = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    let int_digits = &s[int_start..i];
    let mut frac_digits = "";
    if i < bytes.len() && bytes[i] == b'.' {
        let frac_start = i + 1;
        let mut j = frac_start;
        while j < bytes.len() && bytes[j].is_ascii_digit() {
            j += 1;
        }
        if !int_digits.is_empty() || j > frac_start {
            frac_digits = &s[frac_start..j];
            i = j;
        }
    }
    if int_digits.is_empty() && frac_digits.is_empty() {
        return None;
    }
    let mut exponent = String::new();
    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        let mut j = i + 1;
        let mut exp_sign = "";
        if j < bytes.len() && (bytes[j] == b'+' || bytes[j] == b'-') {
            if bytes[j] == b'-' {
                exp_sign = "-";
            }
            j += 1;
        }
        let exp_start = j;
        while j < bytes.len() && bytes[j].is_ascii_digit() {
            j += 1;
        }
        if j > exp_start {
            exponent = format!("e{exp_sign}{}", &s[exp_start..j]);
            i = j;
        }
    }
    let int_digits = if int_digits.is_empty() {
        "0"
    } else {
        int_digits
    };
    let frac_digits = if frac_digits.is_empty() {
        "0"
    } else {
        frac_digits
    };
    Some((format!("{sign}{int_digits}.{frac_digits}{exponent}"), i))
}

fn parse_canonical(canonical: &str) -> f64 {
    match canonical {
        "inf" => f64::INFINITY,
        "-inf" => f64::NEG_INFINITY,
        _ => canonical.parse::<f64>().unwrap_or(f64::NAN),
    }
}

/// `Number(string)` (the `StringToNumber` abstract operation).
pub fn js_string_to_number(s: &str) -> f64 {
    let t = js_trim(s);
    if t.is_empty() {
        return 0.0;
    }
    if t.len() > 2 && t.is_char_boundary(2) {
        let (prefix, rest) = t.split_at(2);
        match prefix {
            "0x" | "0X" => return parse_digits_radix(rest, 16),
            "0o" | "0O" => return parse_digits_radix(rest, 8),
            "0b" | "0B" => return parse_digits_radix(rest, 2),
            _ => {}
        }
    }
    match scan_decimal_literal(t) {
        Some((canonical, consumed)) if consumed == t.len() => parse_canonical(&canonical),
        _ => f64::NAN,
    }
}

/// `Number(value)` where `value` may be `undefined`.
pub fn js_optional_string_to_number(s: Option<&str>) -> f64 {
    s.map_or(f64::NAN, js_string_to_number)
}

/// `parseFloat(string)`
pub fn js_parse_float(s: &str) -> f64 {
    let t = js_trim_start(s);
    match scan_decimal_literal(t) {
        Some((canonical, _)) => parse_canonical(&canonical),
        None => f64::NAN,
    }
}

/// `new TextDecoder(getEncoding(data)).decode(data)` from the original `utils.ts`.
pub fn decode_text(data: &[u8]) -> String {
    let encoding = if data.len() >= 2 && data[0] == 0xff && data[1] == 0xfe {
        encoding_rs::UTF_16LE
    } else if data.len() >= 2 && data[0] == 0xfe && data[1] == 0xff {
        encoding_rs::UTF_16BE
    } else {
        encoding_rs::UTF_8
    };
    let (text, _had_errors) = encoding.decode_with_bom_removal(data);
    text.into_owned()
}

/// `String.fromCharCode.apply(null, bytes)` (Latin-1 decoding, as used by `midi-file`).
pub fn latin1_to_string(bytes: &[u8]) -> String {
    bytes.iter().map(|b| char::from(*b)).collect()
}

/// lodash's `hasUnicode` test.
fn lodash_has_unicode(s: &str) -> bool {
    s.chars().any(|c| {
        let cp = c as u32;
        cp == 0x200d
            || cp >= 0x10000
            || (0x0300..=0x036f).contains(&cp)
            || (0xfe20..=0xfe2f).contains(&cp)
            || (0x20d0..=0x20ff).contains(&cp)
            || cp == 0xfe0e
            || cp == 0xfe0f
    })
}

fn is_combo(cp: u32) -> bool {
    (0x0300..=0x036f).contains(&cp)
        || (0xfe20..=0xfe2f).contains(&cp)
        || (0x20d0..=0x20ff).contains(&cp)
}
fn is_fitz(cp: u32) -> bool {
    (0x1f3fb..=0x1f3ff).contains(&cp)
}
fn is_regional(cp: u32) -> bool {
    (0x1f1e6..=0x1f1ff).contains(&cp)
}

/// lodash's `unicodeToArray` (splits `s` into "symbols" using lodash's `reUnicode`).
fn lodash_unicode_to_array(s: &str) -> Vec<String> {
    let cps: Vec<char> = s.chars().collect();
    let cp = |i: usize| cps.get(i).map(|c| *c as u32);
    let mut symbols = Vec::new();
    let mut i = 0;
    while i < cps.len() {
        let start = i;
        let Some(first) = cp(i) else { break };
        // rsFitz(?=rsFitz)
        if is_fitz(first) && cp(i + 1).is_some_and(is_fitz) {
            symbols.push(cps[i].to_string());
            i += 1;
            continue;
        }
        // rsSymbol
        if first < 0x10000 {
            i += 1;
            if cp(i).is_some_and(is_combo) {
                i += 1;
            }
        } else if is_regional(first) && cp(i + 1).is_some_and(is_regional) {
            i += 2;
        } else {
            i += 1;
        }
        // rsSeq = rsOptVar + reOptMod + rsOptJoin
        let opt_var_mod = |i: &mut usize| {
            if cp(*i).is_some_and(|c| c == 0xfe0e || c == 0xfe0f) {
                *i += 1;
            }
            if cp(*i).is_some_and(|c| is_combo(c) || is_fitz(c)) {
                *i += 1;
            }
        };
        opt_var_mod(&mut i);
        while cp(i) == Some(0x200d) {
            match cp(i + 1) {
                Some(next) if next < 0x10000 => i += 2,
                Some(next) if is_regional(next) && cp(i + 2).is_some_and(is_regional) => i += 3,
                Some(_) => i += 2,
                None => break,
            }
            opt_var_mod(&mut i);
        }
        symbols.push(cps[start..i].iter().collect());
    }
    symbols
}

/// lodash `_.truncate(string, { length })` with the default `'...'` omission.
pub fn lodash_truncate(s: &str, length: usize) -> String {
    const OMISSION: &str = "...";
    if lodash_has_unicode(s) {
        let symbols = lodash_unicode_to_array(s);
        if length >= symbols.len() {
            return s.to_string();
        }
        let end = length.saturating_sub(OMISSION.len());
        if end < 1 {
            return OMISSION.to_string();
        }
        return format!("{}{OMISSION}", symbols[..end].concat());
    }
    let units: Vec<u16> = s.encode_utf16().collect();
    if length >= units.len() {
        return s.to_string();
    }
    let end = length.saturating_sub(OMISSION.len());
    if end < 1 {
        return OMISSION.to_string();
    }
    format!("{}{OMISSION}", String::from_utf16_lossy(&units[..end]))
}

/// lodash `_.min` / `_.max` over optional numbers (`undefined`/`null`/`NaN` entries are skipped).
pub fn lodash_extremum(
    values: impl IntoIterator<Item = Option<f64>>,
    take_max: bool,
) -> Option<f64> {
    let mut computed: Option<f64> = None;
    for current in values.into_iter().flatten() {
        let replace = match computed {
            None => !current.is_nan(),
            Some(previous) => {
                if take_max {
                    current > previous
                } else {
                    current < previous
                }
            }
        };
        if replace {
            computed = Some(current);
        }
    }
    computed
}

/// JS truthiness of a number.
pub fn is_truthy(x: f64) -> bool {
    x != 0.0 && !x.is_nan()
}

/// The message V8 produces for `BigInt(x)` when `x` is not an integer.
pub fn to_bigint64(x: f64) -> Result<i64, String> {
    if !is_integer(x) {
        return Err(format!(
            "The number {} cannot be converted to a BigInt because it is not an integer",
            number_to_string(x)
        ));
    }
    // `DataView.setBigInt64` wraps modulo 2^64
    if x.abs() < 2f64.powi(63) {
        return Ok(x as i64);
    }
    let modulo = x.rem_euclid(18_446_744_073_709_551_616.0);
    Ok(modulo as u64 as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_formatting_matches_js() {
        assert_eq!(number_to_string(1.0), "1");
        assert_eq!(number_to_string(-0.0), "0");
        assert_eq!(lodash_number_to_string(-0.0), "-0");
        assert_eq!(number_to_string(1.5), "1.5");
        assert_eq!(number_to_string(1e21), "1e+21");
        assert_eq!(number_to_string(1e-7), "1e-7");
        assert_eq!(number_to_string(123456.789), "123456.789");
        assert_eq!(number_to_string(f64::NAN), "NaN");
        assert_eq!(number_to_string(f64::INFINITY), "Infinity");
        assert_eq!(number_to_string(0.1 + 0.2), "0.30000000000000004");
    }

    #[test]
    fn rounding_matches_js() {
        assert_eq!(math_round(2.5), 3.0);
        assert_eq!(math_round(-2.5), -2.0);
        assert_eq!(math_round(0.499_999_999_999_999_94), 0.0);
        assert_eq!(lodash_round(1.005, 2), 1.01);
        assert_eq!(lodash_round(1234.5678, 3), 1234.568);
        assert_eq!(lodash_floor(59.999, 2), 59.99);
        assert_eq!(lodash_round(1e-7, 3), 0.0);
    }

    #[test]
    fn to_fixed_matches_js() {
        assert_eq!(to_fixed(1.005, 2), "1.00");
        assert_eq!(to_fixed(0.125, 2), "0.13");
        assert_eq!(to_fixed(7.5, 2), "7.50");
        assert_eq!(to_fixed(0.0, 2), "0.00");
        assert_eq!(to_fixed(-0.001, 2), "-0.00");
        assert_eq!(to_fixed(59.995, 2), "59.99");
        assert_eq!(to_fixed(99.999, 2), "100.00");
        assert_eq!(to_fixed(f64::NAN, 2), "NaN");
        assert_eq!(to_fixed(f64::INFINITY, 2), "Infinity");
    }

    #[test]
    fn string_to_number_matches_js() {
        assert_eq!(js_string_to_number(" 480 "), 480.0);
        assert_eq!(js_string_to_number(""), 0.0);
        assert_eq!(js_string_to_number("0x1A"), 26.0);
        assert_eq!(js_string_to_number("1e3"), 1000.0);
        assert_eq!(js_string_to_number(".5"), 0.5);
        assert_eq!(js_string_to_number("5."), 5.0);
        assert_eq!(js_string_to_number("-Infinity"), f64::NEG_INFINITY);
        assert!(js_string_to_number("1_000").is_nan());
        assert!(js_string_to_number("inf").is_nan());
        assert!(js_string_to_number("-0x10").is_nan());
        assert!(js_string_to_number("12abc").is_nan());
    }

    #[test]
    fn parse_float_matches_js() {
        assert_eq!(js_parse_float("1.5abc"), 1.5);
        assert_eq!(js_parse_float("  -3"), -3.0);
        assert_eq!(js_parse_float("0x10"), 0.0);
        assert_eq!(js_parse_float("1e"), 1.0);
        assert_eq!(js_parse_float("1e+"), 1.0);
        assert_eq!(js_parse_float("Infinityx"), f64::INFINITY);
        assert!(js_parse_float("abc").is_nan());
        assert!(js_parse_float(".").is_nan());
        assert!(js_parse_float("-").is_nan());
    }

    #[test]
    fn int32_conversions_match_js() {
        assert_eq!(to_int32(4_294_967_295.0), -1);
        assert_eq!(to_int32(-1.5), -1);
        assert_eq!(to_int32(f64::NAN), 0);
        assert_eq!(to_uint32(-1.0), 4_294_967_295);
        assert_eq!(to_uint32(480.7), 480);
    }

    #[test]
    fn trim_uses_js_whitespace() {
        assert_eq!(js_trim("\u{FEFF} a \u{A0}"), "a");
        assert_eq!(js_trim("\u{85}a"), "\u{85}a");
    }

    #[test]
    fn truncate_matches_lodash() {
        let short = "a".repeat(200);
        assert_eq!(lodash_truncate(&short, 200), short);
        let long = "b".repeat(201);
        assert_eq!(
            lodash_truncate(&long, 200),
            format!("{}...", "b".repeat(197))
        );
        let emoji = "😀".repeat(201);
        assert_eq!(
            lodash_truncate(&emoji, 200),
            format!("{}...", "😀".repeat(197))
        );
    }

    #[test]
    fn decodes_text_like_text_decoder() {
        assert_eq!(decode_text(b"\xEF\xBB\xBFabc"), "abc");
        assert_eq!(decode_text(&[0xFF, 0xFE, b'a', 0, b'b', 0]), "ab");
        assert_eq!(decode_text(&[0xFE, 0xFF, 0, b'a']), "a");
        assert_eq!(decode_text(b"a\xFFb"), "a\u{FFFD}b");
    }
}
