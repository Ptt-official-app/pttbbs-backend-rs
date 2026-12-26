//! `encoding/json` encoding, with HTML escaping as `json.Marshal` and gin's `c.JSON` use it.

use super::super::GoValue;
use super::super::error::Result;

const HEX: &[u8; 16] = b"0123456789abcdef";

/// `json.Marshal`.
pub fn to_vec(value: &dyn GoValue) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    value.json_encode(&mut out)?;
    Ok(out)
}

/// `json.Marshal` as a string. The encoder only writes valid UTF-8.
pub fn to_string(value: &dyn GoValue) -> Result<String> {
    Ok(String::from_utf8_lossy(&to_vec(value)?).into_owned())
}

/// Writes a JSON string. The bytes need not be valid UTF-8.
pub fn write_string(out: &mut Vec<u8>, text: &[u8]) {
    out.push(b'"');
    for chunk in text.utf8_chunks() {
        for c in chunk.valid().chars() {
            write_char(out, c);
        }
        for _ in chunk.invalid() {
            out.extend_from_slice(b"\\ufffd");
        }
    }
    out.push(b'"');
}

fn write_char(out: &mut Vec<u8>, c: char) {
    match c {
        '\\' | '"' => out.extend_from_slice(&[b'\\', c as u8]),
        '\x08' => out.extend_from_slice(b"\\b"),
        '\x0c' => out.extend_from_slice(b"\\f"),
        '\n' => out.extend_from_slice(b"\\n"),
        '\r' => out.extend_from_slice(b"\\r"),
        '\t' => out.extend_from_slice(b"\\t"),
        '\0'..='\x1f' | '<' | '>' | '&' => {
            let b = c as u8;
            out.extend_from_slice(b"\\u00");
            out.push(HEX[usize::from(b >> 4)]);
            out.push(HEX[usize::from(b & 0xf)]);
        }
        '\u{2028}' => out.extend_from_slice(b"\\u2028"),
        '\u{2029}' => out.extend_from_slice(b"\\u2029"),
        c => out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes()),
    }
}
