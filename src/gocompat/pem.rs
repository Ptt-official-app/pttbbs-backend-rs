//! Go's `encoding/pem`. The parsers of the crates insist on lines of 64 characters.

use super::base64::Encoding;

const BEGIN: &[u8] = b"-----BEGIN ";
const END: &[u8] = b"\n-----END ";
const DASHES: &[u8] = b"-----";

/// The content of the first block that `pem.Decode` finds. Its type is not looked at.
pub fn decode(data: &[u8]) -> Option<Vec<u8>> {
    let mut searched = 0;
    loop {
        let end = searched + find(&data[searched..], END)?;
        let trailer = end + END.len();
        // The last BEGIN before the END, so one without an END of its own is skipped.
        let begin = rfind(&data[searched..end], BEGIN).map(|begin| begin + searched);
        let begin = begin.filter(|begin| *begin == searched || data[begin - 1] == b'\n');
        let label = begin.and_then(|begin| {
            let (line, body) = split_line(data, begin + BEGIN.len());
            Some((line.strip_suffix(DASHES)?, body))
        });
        searched = trailer;
        let Some((label, start)) = label else {
            continue;
        };

        let body = skip_headers(data, start)?;
        if body > start && body > end {
            if body > trailer {
                return None;
            }
            continue;
        }
        if !ends_block(data, trailer, label) {
            continue;
        }
        // An empty block shares its only line break between both of its lines.
        let text = data.get(body..end).unwrap_or_default();
        let text: Vec<u8> = text
            .iter()
            .copied()
            .filter(|c| !matches!(c, b' ' | b'\t'))
            .collect();
        if let Ok(content) = Encoding::Std.decode(&text) {
            return Some(content);
        }
    }
}

/// Where the first line without a colon starts. `None` if the data ends before it.
fn skip_headers(data: &[u8], mut position: usize) -> Option<usize> {
    while position < data.len() {
        let (line, next) = split_line(data, position);
        if !line.contains(&b':') {
            return Some(position);
        }
        position = next;
    }
    None
}

/// Whether the END line has the type of the BEGIN line and nothing behind it.
fn ends_block(data: &[u8], trailer: usize, label: &[u8]) -> bool {
    let rest = data[trailer..].strip_prefix(label);
    let rest = rest.and_then(|rest| rest.strip_prefix(DASHES));
    rest.is_some_and(|rest| split_line(rest, 0).0.is_empty())
}

/// The line at the position, without the white space at its end, and where the next one starts.
fn split_line(data: &[u8], position: usize) -> (&[u8], usize) {
    let rest = &data[position..];
    let (mut line, next) = match rest.iter().position(|c| *c == b'\n') {
        Some(end) => (&rest[..end], position + end + 1),
        None => (rest, data.len()),
    };
    if next > position + line.len() {
        line = line.strip_suffix(b"\r").unwrap_or(line);
    }
    while let [start @ .., b' ' | b'\t'] = line {
        line = start;
    }
    (line, next)
}

fn find(data: &[u8], pattern: &[u8]) -> Option<usize> {
    data.windows(pattern.len()).position(|part| part == pattern)
}

fn rfind(data: &[u8], pattern: &[u8]) -> Option<usize> {
    data.windows(pattern.len())
        .rposition(|part| part == pattern)
}
