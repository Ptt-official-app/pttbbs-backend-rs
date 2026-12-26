//! Go's `encoding/base64`. Decoding is separate from the `base64` crate because Go skips line
//! breaks, accepts non-zero trailing bits and reports the offset in its error.

use std::fmt;

use base64::Engine;
use base64::engine::general_purpose;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    /// `base64.StdEncoding`
    Std,
    /// `base64.URLEncoding`
    Url,
    /// `base64.RawURLEncoding`
    RawUrl,
}

/// `base64.CorruptInputError`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CorruptInputError(pub usize);

impl fmt::Display for CorruptInputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "illegal base64 data at input byte {}", self.0)
    }
}

impl std::error::Error for CorruptInputError {}

impl Encoding {
    pub fn encode(self, data: &[u8]) -> String {
        match self {
            Encoding::Std => general_purpose::STANDARD.encode(data),
            Encoding::Url => general_purpose::URL_SAFE.encode(data),
            Encoding::RawUrl => general_purpose::URL_SAFE_NO_PAD.encode(data),
        }
    }

    pub fn decode(self, text: &[u8]) -> Result<Vec<u8>, CorruptInputError> {
        let mut out = Vec::with_capacity(text.len() / 4 * 3 + 3);
        let mut pos = 0;
        while pos < text.len() {
            pos = self.decode_quantum(&mut out, text, pos)?;
        }
        Ok(out)
    }

    fn sextet(self, c: u8) -> Option<u8> {
        let (plus, slash) = match self {
            Encoding::Std => (b'+', b'/'),
            Encoding::Url | Encoding::RawUrl => (b'-', b'_'),
        };
        match c {
            b'A'..=b'Z' => Some(c - b'A'),
            b'a'..=b'z' => Some(c - b'a' + 26),
            b'0'..=b'9' => Some(c - b'0' + 52),
            c if c == plus => Some(62),
            c if c == slash => Some(63),
            _ => None,
        }
    }

    /// Decodes up to four characters and returns the next position.
    fn decode_quantum(
        self,
        out: &mut Vec<u8>,
        text: &[u8],
        mut pos: usize,
    ) -> Result<usize, CorruptInputError> {
        let padded = self != Encoding::RawUrl;
        let mut sextets = Vec::with_capacity(4);
        while sextets.len() < 4 {
            let Some(&c) = text.get(pos) else {
                match sextets.len() {
                    0 => return Ok(pos),
                    n if n == 1 || padded => return Err(CorruptInputError(pos - n)),
                    _ => break,
                }
            };
            pos += 1;
            if let Some(sextet) = self.sextet(c) {
                sextets.push(sextet);
                continue;
            }
            if is_line_break(c) {
                continue;
            }
            if !padded || c != b'=' || sextets.len() < 2 {
                return Err(CorruptInputError(pos - 1));
            }
            if sextets.len() == 2 {
                pos = skip_line_breaks(text, pos);
                match text.get(pos) {
                    None => return Err(CorruptInputError(text.len())),
                    Some(b'=') => pos += 1,
                    Some(_) => return Err(CorruptInputError(pos - 1)),
                }
            }
            pos = skip_line_breaks(text, pos);
            if pos < text.len() {
                return Err(CorruptInputError(pos));
            }
            break;
        }

        let mut bits = 0u32;
        for i in 0..4 {
            bits = bits << 6 | u32::from(sextets.get(i).copied().unwrap_or_default());
        }
        let bytes = bits.to_be_bytes();
        out.extend_from_slice(&bytes[1..sextets.len()]);
        Ok(pos)
    }
}

fn is_line_break(c: u8) -> bool {
    matches!(c, b'\n' | b'\r')
}

fn skip_line_breaks(text: &[u8], mut pos: usize) -> usize {
    while text.get(pos).is_some_and(|c| is_line_break(*c)) {
        pos += 1;
    }
    pos
}
