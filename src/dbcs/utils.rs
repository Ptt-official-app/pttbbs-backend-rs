//! The functions of the Go packages `strings` and `bytes` that the parsers need. The text of an
//! article can hold any bytes, so they work on bytes.

use md5::{Digest, Md5};

use crate::gocompat::base64::Encoding;

/// Empty for no bytes, which is how an absent signature is told apart.
pub fn md5sum(the_bytes: &[u8]) -> String {
    if the_bytes.is_empty() {
        return String::new();
    }
    Encoding::RawUrl.encode(&Md5::digest(the_bytes))
}

pub(super) fn index_byte(text: &[u8], byte: u8) -> Option<usize> {
    // The compiler turns the check of a whole chunk into vector instructions. After each comment,
    // the rest of the article is scanned again, so this is where long articles spend their time.
    const CHUNK_LEN: usize = 32;
    let has_byte =
        |chunk: &[u8; CHUNK_LEN]| chunk.iter().fold(false, |has, each| has | (*each == byte));
    let n_chunks = text
        .as_chunks::<CHUNK_LEN>()
        .0
        .iter()
        .take_while(|chunk| !has_byte(chunk))
        .count();
    let start = n_chunks * CHUNK_LEN;
    let idx = text[start..].iter().position(|each| *each == byte)?;
    Some(start + idx)
}

pub(super) fn index(text: &[u8], pattern: &[u8]) -> Option<usize> {
    let mut start = 0;
    while let Some(idx) = index_byte(&text[start..], pattern[0]) {
        start += idx;
        if text[start..].starts_with(pattern) {
            return Some(start);
        }
        start += 1;
    }
    None
}

pub(super) fn split_once<'a>(text: &'a [u8], pattern: &[u8]) -> Option<(&'a [u8], &'a [u8])> {
    index(text, pattern).map(|idx| (&text[..idx], &text[idx + pattern.len()..]))
}

/// Splits after the first newline. All of the text is one line if there is none.
pub(super) fn split_line(text: &[u8]) -> (&[u8], &[u8]) {
    let end = index_byte(text, b'\n').map_or(text.len(), |idx| idx + 1);
    text.split_at(end)
}

/// `strings.TrimSpace`. An invalid byte is not a space.
pub(super) fn trim_space(text: &[u8]) -> &[u8] {
    let Some(first) = text.utf8_chunks().next() else {
        return text;
    };
    let start = first.valid().len() - first.valid().trim_start().len();
    let text = &text[start..];
    match text.utf8_chunks().last() {
        Some(last) if last.invalid().is_empty() => {
            let n_spaces = last.valid().len() - last.valid().trim_end().len();
            &text[..text.len() - n_spaces]
        }
        _ => text,
    }
}
