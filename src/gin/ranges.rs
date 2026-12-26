//! The `Range` header, as `http.ServeContent` reads it.

use crate::gocompat::strconv::parse_int;

/// More ranges than this are ignored.
const MAX_RANGES: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range {
    pub start: u64,
    pub length: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeError {
    Invalid,
    /// Every range begins after the end.
    NoOverlap,
}

impl RangeError {
    pub fn text(self) -> &'static str {
        match self {
            RangeError::Invalid => "invalid range",
            RangeError::NoOverlap => "invalid range: failed to overlap",
        }
    }
}

impl Range {
    /// The value of `Content-Range`.
    pub fn content_range(self, size: u64) -> String {
        let end = i128::from(self.start) + i128::from(self.length) - 1;
        format!("bytes {}-{end}/{size}", self.start)
    }
}

/// The ranges that are sent. None of them stands for the whole content.
pub fn parse(header: &str, size: u64) -> Result<Vec<Range>, RangeError> {
    if header.is_empty() {
        return Ok(Vec::new());
    }
    let ranges = header.strip_prefix("bytes=").ok_or(RangeError::Invalid)?;
    let ranges: Vec<&str> = ranges.split(',').collect();
    if ranges.len() > MAX_RANGES {
        return Ok(Vec::new());
    }
    let mut parsed = Vec::new();
    let mut is_beyond = false;
    for range in ranges.into_iter().map(str::trim_ascii) {
        if range.is_empty() {
            continue;
        }
        match parse_range(range, size)? {
            Some(range) => parsed.push(range),
            None => is_beyond = true,
        }
    }
    if parsed.is_empty() && is_beyond && size > 0 {
        return Err(RangeError::NoOverlap);
    }
    // More than the content itself is only asked for by mistake or to cause work.
    if parsed
        .iter()
        .map(|range| u128::from(range.length))
        .sum::<u128>()
        > size.into()
    {
        parsed.clear();
    }
    Ok(parsed)
}

/// `None` if the range begins after the end.
fn parse_range(range: &str, size: u64) -> Result<Option<Range>, RangeError> {
    let (start, end) = range.split_once('-').ok_or(RangeError::Invalid)?;
    let (start, end) = (start.trim_ascii(), end.trim_ascii());
    if start.is_empty() {
        if end.starts_with('-') {
            return Err(RangeError::Invalid);
        }
        let length = number(end)?.min(size);
        let start = size - length;
        return Ok(Some(Range { start, length }));
    }
    let start = number(start)?;
    if start >= size {
        return Ok(None);
    }
    let end = if end.is_empty() {
        size - 1
    } else {
        number(end)?
    };
    if start > end {
        return Err(RangeError::Invalid);
    }
    let length = end.min(size - 1) - start + 1;
    Ok(Some(Range { start, length }))
}

fn number(text: &str) -> Result<u64, RangeError> {
    let number = parse_int(text, 10, 64).map_err(|_| RangeError::Invalid)?;
    number.try_into().map_err(|_| RangeError::Invalid)
}
