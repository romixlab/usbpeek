//! JSON for programs, in ASCII only: a reader may decode the bytes in pieces, wherever a piece happens to end.

use serde::Serialize;
use std::fmt::Write as _;

/// Over several lines, with a line end.
pub(crate) fn pretty(value: &impl Serialize) -> Result<String, serde_json::Error> {
    Ok(ascii(&serde_json::to_string_pretty(value)?) + "\n")
}

/// On one line, without the line end.
pub(crate) fn line(value: &impl Serialize) -> Result<String, serde_json::Error> {
    Ok(ascii(&serde_json::to_string(value)?))
}

/// Outside of strings JSON is ASCII anyway, so every other character stands in a string and may be escaped.
fn ascii(json: &str) -> String {
    let mut out = String::with_capacity(json.len());
    for c in json.chars() {
        if c.is_ascii() {
            out.push(c);
            continue;
        }
        for unit in c.encode_utf16(&mut [0; 2]) {
            write!(out, "\\u{unit:04x}").expect("a String takes everything");
        }
    }
    out
}
