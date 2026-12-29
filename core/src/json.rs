//! Minimal JSON writer.
//!
//! The core exchanges data with the Qt front-end as JSON, but pulling in a
//! serialization crate for six small documents would cost more build time than
//! the entire parser. This module only needs to emit objects, arrays, strings,
//! numbers and booleans; callers build values with the helper functions below.

use std::fmt::Write as _;

pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

pub fn string(s: &str) -> String {
    format!("\"{}\"", escape(s))
}

pub fn opt_u64(v: Option<u64>) -> String {
    match v {
        Some(n) => n.to_string(),
        None => "null".to_string(),
    }
}

pub fn boolean(v: bool) -> &'static str {
    if v {
        "true"
    } else {
        "false"
    }
}

pub fn error(message: &str) -> String {
    format!("{{\"ok\":false,\"error\":{}}}", string(message))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_control_and_quote_characters() {
        assert_eq!(escape("a\"b\\c\n\t\u{1}"), "a\\\"b\\\\c\\n\\t\\u0001");
        assert_eq!(string("Müller"), "\"Müller\"");
        assert_eq!(opt_u64(None), "null");
        assert_eq!(opt_u64(Some(7)), "7");
    }
}