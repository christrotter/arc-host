//! JSON as each program that shares these files writes it, so a file changes only where its content does.

use std::cmp::Ordering;
use std::fmt::Write;

use serde_json::{Map, Value};

/// Who a file was last written by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// the old app: Swift's `JSONSerialization` with pretty-printed, sorted keys and without escaped slashes
    Swift,
    /// the old host after a merge: `serde_json::to_vec_pretty`
    Serde,
}

/// A value over several lines, its objects' keys in the program's own order.
pub fn pretty(value: &Value, style: Style) -> String {
    let mut out = String::new();
    write_pretty(&mut out, value, style, 0);
    out
}

fn write_pretty(out: &mut String, value: &Value, style: Style, depth: usize) {
    let (open, close, entries): (char, char, Vec<(Option<&String>, &Value)>) = match value {
        Value::Array(list) => ('[', ']', list.iter().map(|v| (None, v)).collect()),
        Value::Object(map) => {
            let mut entries: Vec<_> = map.iter().collect();
            match style {
                Style::Swift => entries.sort_by(|a, b| swift_order(a.0, b.0)),
                Style::Serde => entries.sort_by_key(|(k, _)| *k),
            }
            ('{', '}', entries.into_iter().map(|(k, v)| (Some(k), v)).collect())
        }
        Value::String(text) => return write_string(out, text),
        other => return out.push_str(&other.to_string()),
    };
    out.push(open);
    if entries.is_empty() {
        if style == Style::Swift {
            out.push_str("\n\n");
            out.push_str(&"  ".repeat(depth));
        }
        return out.push(close);
    }
    for (i, (key, value)) in entries.into_iter().enumerate() {
        out.push_str(if i == 0 { "\n" } else { ",\n" });
        out.push_str(&"  ".repeat(depth + 1));
        if let Some(key) = key {
            write_string(out, key);
            out.push_str(if style == Style::Swift { " : " } else { ": " });
        }
        write_pretty(out, value, style, depth + 1);
    }
    out.push('\n');
    out.push_str(&"  ".repeat(depth));
    out.push(close);
}

/// Both escape the same characters, the same way.
fn write_string(out: &mut String, text: &str) {
    out.push_str(&Value::from(text).to_string());
}

/// A value on one line, as Python's `json.dumps(value, sort_keys=True)` writes it.
pub fn line(value: &Value) -> String {
    let list = |parts: Vec<String>| parts.join(", ");
    match value {
        Value::Array(values) => format!("[{}]", list(values.iter().map(line).collect())),
        Value::Object(map) => format!("{{{}}}", list(sorted(map).into_iter().map(|(k, v)| field(k, v)).collect())),
        Value::String(text) => python_string(text),
        other => other.to_string(),
    }
}

/// `"name": value`, the same way.
pub fn field(name: &str, value: &Value) -> String {
    format!("{}: {}", python_string(name), line(value))
}

/// In order of name. A map's own order isn't to be relied on: any crate in the build can change it.
pub fn sorted(map: &Map<String, Value>) -> Vec<(&String, &Value)> {
    let mut entries: Vec<_> = map.iter().collect();
    entries.sort_by_key(|(name, _)| *name);
    entries
}

fn python_string(text: &str) -> String {
    let mut out = String::from('"');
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
            _ => c.encode_utf16(&mut [0; 2]).iter().for_each(|unit| _ = write!(out, "\\u{unit:04x}")),
        }
    }
    out.push('"');
    out
}

/// The order Swift puts keys in: punctuation, then numbers by value, then letters in either case, and the first
/// difference in case or in leading zeros only for keys that are otherwise the same. Checked against Swift for ASCII. Other
/// characters go after letters here, where Swift puts é with e; that only moves lines about.
fn swift_order(a: &str, b: &str) -> Ordering {
    let (a, b) = (tokens(a), tokens(b));
    let by = |key: fn(&Token) -> (u8, usize, String)| a.iter().map(key).cmp(b.iter().map(key));
    by(|t| t.main.clone()).then_with(|| a.iter().map(|t| t.tie).cmp(b.iter().map(|t| t.tie)))
}

/// A character of a key, or a whole number in it.
struct Token {
    /// its kind, its place among them or a number's length, and a number's digits
    main: (u8, usize, String),
    tie: usize,
}

fn tokens(key: &str) -> Vec<Token> {
    const PUNCTUATION: &str = " _-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$";
    let mut out = Vec::new();
    let mut rest = key.chars().peekable();
    while let Some(c) = rest.next() {
        out.push(match c {
            '0'..='9' => {
                let mut digits = String::from(c);
                while let Some(d) = rest.next_if(char::is_ascii_digit) {
                    digits.push(d);
                }
                let value = digits.trim_start_matches('0');
                Token { main: (1, value.len(), value.into()), tie: digits.len() - value.len() }
            }
            _ => match PUNCTUATION.find(c) {
                Some(place) => Token { main: (0, place, String::new()), tie: 0 },
                None => Token {
                    main: (2, c.to_ascii_lowercase() as usize, String::new()),
                    tie: usize::from(c.is_ascii_uppercase()),
                },
            },
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn as_swift_writes_it() {
        let value = json!({"b": {}, "a": [1, "x/y\t\u{1}é"], "B": [], "a10": true, "a9": null});
        let expected = "{\n  \"a\" : [\n    1,\n    \"x/y\\t\\u0001é\"\n  ],\n  \"a9\" : null,\n  \"a10\" : true,\n  \"b\" : {\n\n  },\n  \"B\" : [\n\n  ]\n}";
        assert_eq!(pretty(&value, Style::Swift), expected);
    }

    #[test]
    fn as_serde_writes_it() {
        let value = json!({"b": {}, "a": [1, "x"], "B": []});
        assert_eq!(
            pretty(&value, Style::Serde),
            "{\n  \"B\": [],\n  \"a\": [\n    1,\n    \"x\"\n  ],\n  \"b\": {}\n}"
        );
        assert_eq!(pretty(&value, Style::Serde), serde_json::to_string_pretty(&value).unwrap());
    }

    #[test]
    fn as_python_writes_it() {
        assert_eq!(
            line(&json!({"b": [1, 2], "a": "é🙂\u{7f}\"\\\n"})),
            r#"{"a": "\u00e9\ud83d\ude42\u007f\"\\\n", "b": [1, 2]}"#
        );
    }

    #[test]
    fn swifts_order_of_keys() {
        // as Swift sorted them
        let swifts =
            ["_NAV", "-a", "7", "007", "10", "a", "A", "a b", "A_b", "a1", "a01", "ab", "aB", "Ab", "b", "Zoom!"];
        let mut keys = swifts;
        keys.sort();
        assert_ne!(keys, swifts);
        keys.sort_by(|a, b| swift_order(a, b));
        assert_eq!(keys, swifts);
    }
}
