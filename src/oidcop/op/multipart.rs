//! Go's `mime/multipart`: the values of a `multipart/form-data` body. Files are left out, since
//! the provider has no use for them.

use super::media_type::{self, Param};
use crate::gocompat::error::{Error, Result};
use crate::gocompat::gostring::decode_utf8;

const MAX_PARTS: usize = 1000;
const MAX_HEADERS: usize = 10_000;

/// Go cannot look at more of a line than its buffer holds.
const MAX_LINE: usize = 4096;

const ERR_MALFORMED: Error = Error::new("multipart: malformed body");
/// Clients see it whenever they send a multipart form where JSON is expected.
const ERR_NO_MORE_PARTS: Error = Error::new("multipart: NextPart: EOF");

struct Reader<'a> {
    rest: &'a [u8],
    dash_boundary: Vec<u8>,
    /// A body that starts with a bare line feed uses it everywhere.
    newline: &'static [u8],
    parts_read: usize,
}

struct Part<'a> {
    name: Vec<u8>,
    is_file: bool,
    is_quoted_printable: bool,
    content: &'a [u8],
}

pub fn read_values(body: &[u8], boundary: &[u8]) -> Result<Vec<(String, String)>> {
    if boundary.is_empty() {
        return Err(Error::new("multipart: boundary is empty"));
    }
    let mut reader = Reader {
        rest: body,
        dash_boundary: [b"--", boundary].concat(),
        newline: b"\r\n",
        parts_read: 0,
    };
    let mut values = Vec::new();
    while let Some(part) = reader.next_part()? {
        if reader.parts_read > MAX_PARTS {
            return Err(ERR_MALFORMED);
        }
        if part.name.is_empty() || part.is_file {
            continue;
        }
        let value = if part.is_quoted_printable {
            decode_quoted_printable(part.content)?
        } else {
            part.content.to_vec()
        };
        values.push((decode_utf8(&part.name), decode_utf8(&value)));
    }
    Ok(values)
}

impl<'a> Reader<'a> {
    fn next_part(&mut self) -> Result<Option<Part<'a>>> {
        let mut expects_part = false;
        loop {
            let (line, is_complete) = self.line();
            if self.is_final_boundary(line) {
                return Ok(None);
            }
            if !is_complete {
                return Err(ERR_NO_MORE_PARTS);
            }
            if line.len() > MAX_LINE {
                return Err(ERR_MALFORMED);
            }
            if self.is_delimiter(line) {
                self.parts_read += 1;
                return self.part().map(Some);
            }
            let is_preamble = self.parts_read == 0;
            if expects_part || !is_preamble && line != self.newline {
                return Err(ERR_MALFORMED);
            }
            expects_part = !is_preamble;
        }
    }

    /// Takes a line with its line feed. The last one may have none.
    fn line(&mut self) -> (&'a [u8], bool) {
        let end = self.rest.iter().position(|c| *c == b'\n');
        let (line, rest) = self
            .rest
            .split_at(end.map_or(self.rest.len(), |end| end + 1));
        self.rest = rest;
        (line, end.is_some())
    }

    fn is_final_boundary(&self, line: &[u8]) -> bool {
        line.strip_prefix(self.dash_boundary.as_slice())
            .and_then(|rest| rest.strip_prefix(b"--"))
            .map(trim_blanks_start)
            .is_some_and(|rest| rest.is_empty() || rest == self.newline)
    }

    fn is_delimiter(&mut self, line: &[u8]) -> bool {
        let Some(rest) = line.strip_prefix(self.dash_boundary.as_slice()) else {
            return false;
        };
        let rest = trim_blanks_start(rest);
        if self.parts_read == 0 && rest == b"\n" {
            self.newline = b"\n";
        }
        rest == self.newline
    }

    fn part(&mut self) -> Result<Part<'a>> {
        let mut disposition = None;
        let mut encoding = None;
        for (name, value) in self.headers()? {
            let first = match name.as_slice() {
                b"content-disposition" => &mut disposition,
                b"content-transfer-encoding" => &mut encoding,
                _ => continue,
            };
            first.get_or_insert(value);
        }
        let (name, is_file) = parse_disposition(&disposition.unwrap_or_default());
        Ok(Part {
            name,
            is_file,
            is_quoted_printable: encoding
                .is_some_and(|encoding| encoding.eq_ignore_ascii_case(b"quoted-printable")),
            content: self.content()?,
        })
    }

    /// The names are in lower case. A line that starts with a blank continues the one before.
    fn headers(&mut self) -> Result<Vec<(Vec<u8>, Vec<u8>)>> {
        let mut headers = Vec::new();
        if self.rest.first().is_some_and(is_blank) {
            return Err(ERR_MALFORMED);
        }
        loop {
            let (line, is_complete) = self.line();
            let mut line = trim_blanks(trim_line_end(line)).to_vec();
            if !is_complete {
                return Err(ERR_MALFORMED);
            }
            if line.is_empty() {
                return Ok(headers);
            }
            if !line.contains(&b':') || headers.len() == MAX_HEADERS {
                return Err(ERR_MALFORMED);
            }
            while self.rest.first().is_some_and(is_blank) {
                let (next, _) = self.line();
                line.push(b' ');
                line.extend_from_slice(trim_blanks(trim_line_end(next)));
            }
            headers.push(split_header(&line)?);
        }
    }

    /// The content ends before the line break of the next boundary.
    fn content(&mut self) -> Result<&'a [u8]> {
        let body = self.rest;
        if body.starts_with(&self.dash_boundary) && ends_boundary(&body[self.dash_boundary.len()..])
        {
            return Ok(b"");
        }
        let mut from = 0;
        // The boundary holds no line feed, so each byte is compared at most twice.
        while let Some(at) = body[from..].iter().position(|c| *c == b'\n') {
            let line_feed = from + at;
            from = line_feed + 1;
            let end = from.saturating_sub(self.newline.len());
            let is_newline = body[end..from] == *self.newline;
            let Some(after) = body[from..].strip_prefix(self.dash_boundary.as_slice()) else {
                continue;
            };
            if is_newline && ends_boundary(after) {
                self.rest = &body[from..];
                return Ok(&body[..end]);
            }
        }
        Err(ERR_MALFORMED)
    }
}

/// `matchAfterPrefix`: whether the text after a boundary shows that it is one.
fn ends_boundary(after: &[u8]) -> bool {
    matches!(
        after,
        [] | [b' ' | b'\t' | b'\r' | b'\n', ..] | [b'-', b'-', ..]
    )
}

fn is_blank(c: &u8) -> bool {
    matches!(c, b' ' | b'\t')
}

fn trim_blanks_start(text: &[u8]) -> &[u8] {
    let start = text.iter().position(|c| !is_blank(c));
    &text[start.unwrap_or(text.len())..]
}

fn trim_blanks(text: &[u8]) -> &[u8] {
    let text = trim_blanks_start(text);
    let end = text.iter().rposition(|c| !is_blank(c));
    &text[..end.map_or(0, |end| end + 1)]
}

fn trim_line_end(line: &[u8]) -> &[u8] {
    let line = line.strip_suffix(b"\n").unwrap_or(line);
    line.strip_suffix(b"\r").unwrap_or(line)
}

fn split_header(line: &[u8]) -> Result<(Vec<u8>, Vec<u8>)> {
    let colon = line.iter().position(|c| *c == b':').ok_or(ERR_MALFORMED)?;
    let (name, value) = (&line[..colon], &line[colon + 1..]);
    // Go lets a blank before the colon pass, but does not recognize the name.
    let is_name_char = |c: &u8| c.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~ ".contains(c);
    let is_value_char = |c: &u8| !c.is_ascii_control() || *c == b'\t';
    if name.is_empty() || !name.iter().all(is_name_char) || !value.iter().all(is_value_char) {
        return Err(ERR_MALFORMED);
    }
    Ok((name.to_ascii_lowercase(), trim_blanks_start(value).to_vec()))
}

/// The form name, and whether the part is a file.
fn parse_disposition(value: &[u8]) -> (Vec<u8>, bool) {
    let mut params = [
        Param::new("name"),
        Param::new("filename"),
        Param::new("filename*"),
    ];
    let Ok((disposition, text)) = media_type::parse(value) else {
        return Default::default();
    };
    if disposition != "form-data" || media_type::parse_params(text, &mut params).is_err() {
        return Default::default();
    }
    let [name, file_name, extended] = params;
    let file_name = extended
        .value
        .and_then(|value| media_type::decode_extended(&value))
        .or(file_name.value);
    (
        name.value.unwrap_or_default(),
        file_name.is_some_and(|name| !name.is_empty()),
    )
}

/// Go's `mime/quotedprintable`, which is lenient.
fn decode_quoted_printable(text: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len());
    for line in text.split_inclusive(|c| *c == b'\n') {
        let is_content = |c: &u8| !matches!(c, b'\n' | b'\r' | b' ' | b'\t');
        let content_end = line.iter().rposition(is_content);
        let content = &line[..content_end.map_or(0, |end| end + 1)];
        let line_end: &[u8] = match line {
            [.., b'\r', b'\n'] => b"\r\n",
            [.., b'\n'] => b"\n",
            _ => b"",
        };
        let Some(joined) = content.strip_suffix(b"=") else {
            decode_escapes(content, &mut out)?;
            out.extend_from_slice(line_end);
            continue;
        };
        decode_escapes(joined, &mut out)?;
        let after = trim_blanks_start(&line[content.len()..]);
        let is_soft_break = after.starts_with(b"\n") || after.starts_with(b"\r\n");
        let is_end = after.is_empty() && !joined.is_empty();
        if !is_soft_break && !is_end {
            return Err(ERR_MALFORMED);
        }
    }
    Ok(out)
}

fn decode_escapes(mut line: &[u8], out: &mut Vec<u8>) -> Result<()> {
    while let Some((&c, rest)) = line.split_first() {
        line = rest;
        let digit = |at: usize| rest.get(at).and_then(|c| char::from(*c).to_digit(16));
        match c {
            b'=' => match (digit(0), digit(1)) {
                (Some(high), Some(low)) => {
                    out.push((high << 4 | low) as u8);
                    line = &rest[2..];
                }
                _ if rest.is_empty() => return Err(ERR_MALFORMED),
                _ => out.push(b'='),
            },
            b'\t' | b'\r' | b' '..=b'~' | 0x80.. => out.push(c),
            _ => return Err(ERR_MALFORMED),
        }
    }
    Ok(())
}
