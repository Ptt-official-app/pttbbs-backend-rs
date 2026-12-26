//! Go's `internal/mediatype`: `Content-Type` and `Content-Disposition` headers.

use crate::gocompat::error::{Error, Result};
use crate::gocompat::gostring::decode_utf8;

const ERR_INVALID_PARAMETER: Error = Error::new("mime: invalid media parameter");

/// A parameter that the caller asks for.
pub struct Param {
    name: &'static str,
    pub value: Option<Vec<u8>>,
}

impl Param {
    pub fn new(name: &'static str) -> Self {
        Param { name, value: None }
    }
}

/// Returns the type in lower case and the text of the parameters, which is not checked.
pub fn parse(value: &[u8]) -> Result<(String, &[u8])> {
    let end = value.iter().position(|c| *c == b';').unwrap_or(value.len());
    let media_type = decode_utf8(&value[..end]).to_lowercase().trim().to_string();

    let rest = skip_token(media_type.as_bytes());
    if rest.len() == media_type.len() {
        return Err(Error::new("mime: no media type"));
    }
    if !rest.is_empty() {
        let Some(subtype) = rest.strip_prefix(b"/") else {
            return Err(Error::new("mime: expected slash after first token"));
        };
        let rest = skip_token(subtype);
        if rest.len() == subtype.len() {
            return Err(Error::new("mime: expected token after slash"));
        }
        if !rest.is_empty() {
            return Err(Error::new("mime: unexpected content after media subtype"));
        }
    }
    Ok((media_type, &value[end..]))
}

/// Fills in the values of the wanted parameters. Every parameter must be well-formed.
pub fn parse_params(mut text: &[u8], wanted: &mut [Param]) -> Result<()> {
    loop {
        text = text.trim_ascii_start();
        if matches!(text, [] | [b';', ..] if text.get(1..).is_none_or(is_blank)) {
            return Ok(());
        }
        let (name, value, rest) = split_param(text).ok_or(ERR_INVALID_PARAMETER)?;
        text = rest;
        if let Some(param) = wanted
            .iter_mut()
            .find(|param| param.name.as_bytes() == name)
        {
            if param.value.as_ref().is_some_and(|known| *known != value) {
                return Err(ERR_INVALID_PARAMETER);
            }
            param.value = Some(value);
        }
    }
}

fn is_blank(text: &[u8]) -> bool {
    text.trim_ascii_start().is_empty()
}

fn split_param(text: &[u8]) -> Option<(Vec<u8>, Vec<u8>, &[u8])> {
    let text = text.strip_prefix(b";")?.trim_ascii_start();
    let rest = skip_token(text);
    let name = &text[..text.len() - rest.len()];
    if name.is_empty() {
        return None;
    }
    let text = rest
        .trim_ascii_start()
        .strip_prefix(b"=")?
        .trim_ascii_start();
    let (value, rest) = match text.strip_prefix(b"\"") {
        Some(quoted) => unquote(quoted)?,
        None => {
            let rest = skip_token(text);
            if rest.len() == text.len() {
                return None;
            }
            (text[..text.len() - rest.len()].to_vec(), rest)
        }
    };
    Some((name.to_ascii_lowercase(), value, rest))
}

/// Takes the text after the opening quote.
fn unquote(text: &[u8]) -> Option<(Vec<u8>, &[u8])> {
    let mut value = Vec::new();
    let mut i = 0;
    while let Some(&c) = text.get(i) {
        match c {
            b'"' => return Some((value, &text[i + 1..])),
            b'\r' | b'\n' => return None,
            // Browsers send Windows paths without escaping the backslashes.
            b'\\' if text.get(i + 1).is_some_and(|c| is_special(*c)) => {
                i += 1;
                value.push(text[i]);
            }
            c => value.push(c),
        }
        i += 1;
    }
    None
}

/// The value of an extended parameter: `charset'language'percent-encoded`.
pub fn decode_extended(value: &[u8]) -> Option<Vec<u8>> {
    let mut parts = value.splitn(3, |c| *c == b'\'');
    let charset = parts.next()?.to_ascii_lowercase();
    let mut text = parts.nth(1)?;
    if charset != b"us-ascii" && charset != b"utf-8" {
        return None;
    }
    let mut out = Vec::with_capacity(text.len());
    while let Some((&c, rest)) = text.split_first() {
        text = rest;
        if c != b'%' {
            out.push(c);
            continue;
        }
        let digit = |at: usize| rest.get(at).and_then(|c| char::from(*c).to_digit(16));
        out.push((digit(0)? << 4 | digit(1)?) as u8);
        text = &rest[2..];
    }
    Some(out)
}

fn skip_token(text: &[u8]) -> &[u8] {
    let end = text.iter().position(|c| !is_token_char(*c));
    &text[end.unwrap_or(text.len())..]
}

fn is_token_char(c: u8) -> bool {
    c.is_ascii_graphic() && !is_special(c)
}

fn is_special(c: u8) -> bool {
    b"()<>@,;:\\\"/[]?=".contains(&c)
}
