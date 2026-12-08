//! JSON text the CLI writes, byte for byte as Python's `json.dumps` writes it
//! with its defaults: `", "` and `": "` separators and ASCII-only output.

/// `text` as a JSON string literal: quote, backslash and control characters
/// escaped, and every character outside printable ASCII as `\uXXXX` (UTF-16).
pub fn string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            ' '..='~' => out.push(c),
            _ => {
                let mut units = [0u16; 2];
                for unit in c.encode_utf16(&mut units) {
                    out.push_str(&format!("\\u{unit:04x}"));
                }
            }
        }
    }
    out.push('"');
    out
}

/// The failure envelope `{"error": {"code": …, "message": …}}` and its newline.
pub fn envelope(code: &str, message: &str) -> String {
    format!(
        "{{\"error\": {{\"code\": {}, \"message\": {}}}}}\n",
        string(code),
        string(message)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_as_python_json_dumps_does() {
        // python3 -c 'import json; print(json.dumps("a\x7fé😀\"\\\n\x01\x08\x0c\r\t"))'
        assert_eq!(
            string("a\u{7f}é😀\"\\\n\u{1}\u{8}\u{c}\r\t"),
            r#""a\u007f\u00e9\ud83d\ude00\"\\\n\u0001\b\f\r\t""#
        );
    }

    #[test]
    fn envelope_matches_python_bytes() {
        // python3 -c 'import json; print(json.dumps({"error": {"code": "usage_error", "message": "x"}}))'
        assert_eq!(
            envelope("usage_error", "x"),
            "{\"error\": {\"code\": \"usage_error\", \"message\": \"x\"}}\n"
        );
    }
}
