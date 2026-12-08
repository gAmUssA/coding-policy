//! Python's text semantics where `rexlead/team.py` and `board.py` depend on
//! them: `str.isspace`/`strip`, `str.splitlines`, `repr`, `str()` of a JSON
//! value, `float.__repr__`, and the `unicodedata` properties the board reads.
//!
//! Unicode properties come from ICU4X 2.3's compiled data, Unicode 17, where
//! Python 3.13 has Unicode 15.1: a code point assigned since 15.1 is
//! unassigned (`Cn`) to Python and assigned here.

use crate::json::{Text, Value};
use icu_properties::CodePointMapData;
use icu_properties::props::{CanonicalCombiningClass, EastAsianWidth, GeneralCategory};

/// Python `str.isspace` for one code point.
pub fn is_space(c: u32) -> bool {
    matches!(c, 0x09..=0x0D | 0x1C..=0x20 | 0x85 | 0xA0 | 0x1680 | 0x2000..=0x200A | 0x2028 | 0x2029 | 0x202F | 0x205F | 0x3000)
}

fn space_char(c: char) -> bool {
    is_space(u32::from(c))
}

/// Python `text.strip()`.
pub fn strip(text: &str) -> &str {
    text.trim_matches(space_char)
}

/// Python `bool(text.strip())`.
pub fn has_non_space(text: &Text) -> bool {
    text.code_points().into_iter().any(|c| !is_space(c))
}

/// Python `text.splitlines()`.
pub fn splitlines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let breaks = matches!(
            c,
            '\n' | '\r'
                | '\u{b}'
                | '\u{c}'
                | '\u{1c}'
                | '\u{1d}'
                | '\u{1e}'
                | '\u{85}'
                | '\u{2028}'
                | '\u{2029}'
        );
        if !breaks {
            continue;
        }
        lines.push(&text[start..i]);
        let mut end = i + c.len_utf8();
        if c == '\r' && chars.peek().is_some_and(|&(_, next)| next == '\n') {
            chars.next();
            end += 1;
        }
        start = end;
    }
    if start < text.len() {
        lines.push(&text[start..]);
    }
    lines
}

/// The first line of `text` as `text.splitlines()[:1]` gives it, or None for empty text.
pub fn first_line(text: &str) -> Option<&str> {
    splitlines(text).into_iter().next()
}

/// Python `read_text()` newline handling: `\r\n` and `\r` read as `\n`.
pub fn universal_newlines(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// Python `repr(f)` for a float.
pub fn float_repr(f: f64) -> String {
    if f.is_nan() {
        return "nan".to_string();
    }
    if f.is_infinite() {
        return if f > 0.0 { "inf" } else { "-inf" }.to_string();
    }
    // Rust's `{:e}` gives the shortest round-tripping digits, as Python's repr does.
    let formatted = format!("{f:e}");
    let (mantissa, exponent) = formatted.split_once('e').unwrap_or((&formatted, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let negative = mantissa.starts_with('-');
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let mut out = String::from(if negative { "-" } else { "" });
    if (-4..16).contains(&exponent) {
        let point = exponent + 1;
        if point <= 0 {
            out.push_str("0.");
            out.push_str(&"0".repeat(point.unsigned_abs() as usize));
            out.push_str(&digits);
        } else {
            let point = point as usize;
            if point >= digits.len() {
                out.push_str(&digits);
                out.push_str(&"0".repeat(point - digits.len()));
                out.push_str(".0");
            } else {
                out.push_str(&digits[..point]);
                out.push('.');
                out.push_str(&digits[point..]);
            }
        }
    } else {
        out.push_str(&digits[..1]);
        if digits.len() > 1 {
            out.push('.');
            out.push_str(&digits[1..]);
        }
        out.push_str(&format!(
            "e{}{:02}",
            if exponent < 0 { '-' } else { '+' },
            exponent.unsigned_abs()
        ));
    }
    out
}

/// The general category of a code point, a lone surrogate included.
pub fn category(c: u32) -> GeneralCategory {
    CodePointMapData::<GeneralCategory>::new().get32(c)
}

/// Python `str.isprintable` for one code point.
pub fn is_printable(c: u32) -> bool {
    if c == 0x20 {
        return true;
    }
    !matches!(
        category(c),
        GeneralCategory::Control
            | GeneralCategory::Format
            | GeneralCategory::Surrogate
            | GeneralCategory::PrivateUse
            | GeneralCategory::Unassigned
            | GeneralCategory::LineSeparator
            | GeneralCategory::ParagraphSeparator
            | GeneralCategory::SpaceSeparator
    )
}

/// Python `unicodedata.combining(ch)`.
pub fn combining(c: u32) -> u8 {
    CodePointMapData::<CanonicalCombiningClass>::new()
        .get32(c)
        .0
}

/// Python `unicodedata.east_asian_width(ch) in ("W", "F")`.
pub fn wide(c: u32) -> bool {
    let width = CodePointMapData::<EastAsianWidth>::new().get32(c);
    width == EastAsianWidth::Wide || width == EastAsianWidth::Fullwidth
}

/// Python `repr(text)` for a string.
pub fn repr_text(text: &Text) -> String {
    let points = text.code_points();
    let has = |q: u32| points.contains(&q);
    let quote = if has(0x27) && !has(0x22) { 0x22 } else { 0x27 };
    let mut out = String::new();
    out.push(char::from(quote as u8));
    for c in points {
        match c {
            0x5C => out.push_str("\\\\"),
            0x09 => out.push_str("\\t"),
            0x0A => out.push_str("\\n"),
            0x0D => out.push_str("\\r"),
            _ if c == quote => {
                out.push('\\');
                out.push(char::from(quote as u8));
            }
            _ if c < 0x20 || c == 0x7F => out.push_str(&format!("\\x{c:02x}")),
            _ if c < 0x7F => out.push(char::from(c as u8)),
            _ if is_printable(c) => out.push(char::from_u32(c).unwrap_or('\u{fffd}')),
            _ if c <= 0xFF => out.push_str(&format!("\\x{c:02x}")),
            _ if c <= 0xFFFF => out.push_str(&format!("\\u{c:04x}")),
            _ => out.push_str(&format!("\\U{c:08x}")),
        }
    }
    out.push(char::from(quote as u8));
    out
}

/// Python `repr(text)` for a Rust string.
pub fn repr(text: &str) -> String {
    repr_text(&Text::from(text))
}

/// Python `repr(value)` for a value `json.loads` produced.
pub fn repr_value(value: &Value) -> String {
    match value {
        Value::Null => "None".to_string(),
        Value::Bool(true) => "True".to_string(),
        Value::Bool(false) => "False".to_string(),
        Value::Int(i) => i.to_string(),
        Value::Float(f) => float_repr(*f),
        Value::Str(t) => repr_text(t),
        Value::Array(items) => format!(
            "[{}]",
            items.iter().map(repr_value).collect::<Vec<_>>().join(", ")
        ),
        Value::Object(o) => format!(
            "{{{}}}",
            o.iter()
                .map(|(k, v)| format!("{}: {}", repr_text(k), repr_value(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

/// Python `str(value)` (`"{}".format(value)`) for a value `json.loads` produced.
pub fn str_value(value: &Value) -> Text {
    match value {
        Value::Str(t) => t.clone(),
        other => Text::from(repr_value(other)),
    }
}

/// Python `"{}".format(...)` of a string that may hold a lone surrogate, as UTF-16 units.
pub fn units(text: &Text) -> Vec<u16> {
    match text {
        Text::Utf8(s) => s.encode_utf16().collect(),
        Text::Wide(units) => units.clone(),
    }
}

/// Concatenates pieces of Python text, keeping lone surrogates.
pub fn concat(pieces: &[&Text]) -> Text {
    if let Some(all) = pieces
        .iter()
        .map(|p| p.as_str())
        .collect::<Option<Vec<&str>>>()
    {
        return Text::from(all.concat());
    }
    Text::from_units(pieces.iter().flat_map(|p| units(p)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::{Options, loads};

    #[test]
    fn float_repr_matches_python() {
        // [repr(x) for x in (1e16, 1e15, 0.0001, 0.00001, -0.0, 2.5, 1/3, 1e22, 1.5e-7, 123.456, 5e-324, 1.7976931348623157e308)]
        let cases = [
            (1e16, "1e+16"),
            (1e15, "1000000000000000.0"),
            (0.0001, "0.0001"),
            (0.00001, "1e-05"),
            (-0.0, "-0.0"),
            (2.5, "2.5"),
            (1.0 / 3.0, "0.3333333333333333"),
            (1e22, "1e+22"),
            (1.5e-7, "1.5e-07"),
            (123.456, "123.456"),
            (5e-324, "5e-324"),
            (1.797_693_134_862_315_7e308, "1.7976931348623157e+308"),
            (f64::INFINITY, "inf"),
        ];
        for (f, text) in cases {
            assert_eq!(float_repr(f), text, "{f}");
        }
    }

    #[test]
    fn repr_matches_python() {
        // repr("a'b"), repr('a"b'), repr("a'\"b"), repr("\x00\x7f\x85é\u200b\U0001f600\udcff")
        assert_eq!(repr("a'b"), "\"a'b\"");
        assert_eq!(repr("a\"b"), "'a\"b'");
        assert_eq!(repr("a'\"b"), "'a\\'\"b'");
        let text = loads(
            "\"\\u0000\\u007f\\u0085\\u00e9\\u200b\\ud83d\\ude00\\udcff\"",
            Options::default(),
        )
        .expect("json");
        assert_eq!(repr_value(&text), "'\\x00\\x7f\\x85é\\u200b😀\\udcff'");
        let value = loads(r#"{"a": [1, 1.5, true, null, "x"]}"#, Options::default()).expect("json");
        assert_eq!(repr_value(&value), "{'a': [1, 1.5, True, None, 'x']}");
    }

    #[test]
    fn splitlines_matches_python() {
        // "a\r\nb\rc\x0bd\x1ce\u2028f\n".splitlines() == ['a', 'b', 'c', 'd', 'e', 'f']
        assert_eq!(
            splitlines("a\r\nb\rc\u{b}d\u{1c}e\u{2028}f\n"),
            ["a", "b", "c", "d", "e", "f"]
        );
        assert_eq!(splitlines(""), Vec::<&str>::new());
        assert_eq!(splitlines("\n"), [""]);
    }

    #[test]
    fn strip_uses_python_whitespace() {
        // "\x1c a 　".strip() == "a"; "\u200b".strip() == "\u200b"
        assert_eq!(strip("\u{1c} a \u{3000}"), "a");
        assert_eq!(strip("\u{200b}"), "\u{200b}");
    }
}
