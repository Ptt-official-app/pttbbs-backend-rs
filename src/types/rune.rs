use std::sync::OnceLock;

use super::color::Color;
use super::config_vars::{BIG5_TO_UTF8, UTF8_TO_BIG5};
use crate::go_struct;
use crate::gocompat::error::{Result, read_file};
use crate::gocompat::{Bytes, GoString};

go_struct! {
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Rune {
        /// Go cuts strings at any byte, so this can hold a part of a character.
        pub utf8: GoString => Utf8 json:"text" bson:"utf8";
        pub big5: Bytes => Big5 json:"-" bson:"big5";
        pub dbcs: Bytes => DBCS json:"-" bson:"dbcs";
        pub dbcs_str: GoString => DBCSStr json:"-" bson:"dbcsstr";

        pub color0: Color => Color0 json:"color0" bson:"color0";
        pub color1: Color => Color1 json:"color1" bson:"color1";
    }
}

/// What a character without a Big5 code becomes.
const UNKNOWN_BIG5: [u8; 2] = [0xff, 0xfd];

/// Both directions, indexed by the two-byte code of the source.
pub(crate) struct Big5Tables {
    to_utf8: Vec<Option<char>>,
    to_big5: Vec<Option<[u8; 2]>>,
}

static BIG5_TABLES: OnceLock<Big5Tables> = OnceLock::new();

/// Loads the tables once. Before that, no character can be converted.
pub(crate) fn init_big5() -> Result<()> {
    if BIG5_TABLES.get().is_none() {
        let tables = read_big5_tables(&BIG5_TO_UTF8.get(), &UTF8_TO_BIG5.get())?;
        BIG5_TABLES.get_or_init(|| tables);
    }
    Ok(())
}

pub(crate) fn read_big5_tables(big5_to_utf8: &str, utf8_to_big5: &str) -> Result<Big5Tables> {
    let mut tables = Big5Tables {
        to_utf8: vec![None; 1 << 16],
        to_big5: vec![None; 1 << 16],
    };
    for (big5, ucs) in read_table(big5_to_utf8)? {
        // The code of an ASCII character becomes a zero byte in Go.
        let ucs = if ucs < 0x80 { 0 } else { ucs };
        tables.to_utf8[usize::from(big5)] = char::from_u32(u32::from(ucs));
    }
    for (big5, ucs) in read_table(utf8_to_big5)? {
        tables.to_big5[usize::from(ucs)] = Some(big5.to_be_bytes());
    }
    Ok(tables)
}

/// Reads lines such as `0x8940 0x4E8A` below the header line.
fn read_table(filename: &str) -> Result<Vec<(u16, u16)>> {
    let content = read_file(filename)?;
    let content = String::from_utf8_lossy(&content);
    let parse_code = |code: &str| u16::from_str_radix(code.trim().strip_prefix("0x")?, 16).ok();
    Ok(content
        .split('\n')
        .skip(1)
        .filter_map(|line| {
            let codes = line
                .split_once(' ')
                .and_then(|(big5, ucs)| Some((parse_code(big5)?, parse_code(ucs)?)));
            if codes.is_none() {
                tracing::warn!("{filename}: unable to parse line: {line:?}");
            }
            codes
        })
        .collect())
}

pub(crate) fn big5_char_to_utf8(big5: [u8; 2]) -> Option<char> {
    BIG5_TABLES.get()?.to_utf8[usize::from(u16::from_be_bytes(big5))]
}

pub(crate) fn utf8_char_to_big5(c: char) -> Option<[u8; 2]> {
    let ucs = usize::from(u16::try_from(u32::from(c)).ok()?);
    BIG5_TABLES.get()?.to_big5[ucs]
}

impl Rune {
    pub fn big5_to_utf8(&mut self) {
        if self.utf8.is_empty() {
            self.utf8 = big5_to_utf8(&self.big5).into();
        }
    }

    pub fn utf8_to_big5(&mut self) {
        if self.big5.is_nil() {
            self.big5 = utf8_to_big5(self.utf8.as_bytes());
        }
    }

    /// Fills `dbcs`, with the second color right before the last byte: a double-byte character
    /// can have a different color in each half.
    pub fn utf8_to_dbcs(&mut self, orig_color: &Color, is_add_cr: bool) {
        if !self.dbcs.is_empty() {
            return;
        }
        let big5 = utf8_to_big5(self.utf8.as_bytes());
        let (prefix, postfix) = big5.split_at(big5.len().saturating_sub(1));

        let mut dbcs = Bytes::nil();
        dbcs.extend_from_slice(&self.color0.bytes_with_pre_color(orig_color));
        dbcs.extend_from_slice(prefix);
        dbcs.extend_from_slice(&self.color1.bytes_with_pre_color(&self.color0));
        dbcs.extend_from_slice(postfix);
        if is_add_cr {
            dbcs.push(b'\r');
        }
        self.dbcs = dbcs;
    }
}

/// Drops the characters that the table does not have, and a half character at the end.
pub fn big5_to_utf8(big5: &[u8]) -> String {
    let mut utf8 = String::with_capacity(big5.len() * 3 / 2);
    let mut rest = big5;
    while let [first, after @ ..] = rest {
        if first.is_ascii() {
            utf8.push(char::from(*first));
            rest = after;
            continue;
        }
        let [second, after @ ..] = after else {
            tracing::warn!("Big5ToUtf8: unable to parse big5: big5: {big5:?} p_big5: {rest:?}");
            break;
        };
        utf8.extend(big5_char_to_utf8([*first, *second]));
        rest = after;
    }
    utf8
}

/// A character that Big5 does not have, including invalid UTF-8, becomes `0xFF 0xFD`; see
/// `docs/differences.md`.
pub fn utf8_to_big5(utf8: impl AsRef<[u8]>) -> Bytes {
    let mut rest = utf8.as_ref();
    let mut big5 = Vec::with_capacity(rest.len());
    while let Some(&first) = rest.first() {
        if first.is_ascii() {
            big5.push(first);
            rest = &rest[1..];
            continue;
        }
        let len = match first {
            0xc0..=0xdf => 2,
            0xe0..=0xef => 3,
            _ => usize::MAX,
        };
        let (c, len) = match rest.get(..len) {
            // Go does not check the bytes after the first one, but looks them up together.
            Some(bytes) => (single_char(bytes), len),
            None => (None, undecodable_len(rest)),
        };
        big5.extend(c.and_then(utf8_char_to_big5).unwrap_or(UNKNOWN_BIG5));
        rest = &rest[len..];
    }
    if big5.is_empty() {
        return Bytes::nil();
    }
    big5.into()
}

fn single_char(bytes: &[u8]) -> Option<char> {
    std::str::from_utf8(bytes).ok()?.chars().next()
}

/// The length of the four-byte character or the invalid sequence at the start.
fn undecodable_len(bytes: &[u8]) -> usize {
    // A chunk runs up to the next invalid byte, so without the limit each call reads the whole rest.
    let first_char = &bytes[..bytes.len().min(4)];
    let first = first_char.utf8_chunks().next();
    first
        .map(|chunk| match chunk.valid().chars().next() {
            Some(c) => c.len_utf8(),
            None => chunk.invalid().len(),
        })
        .unwrap_or(bytes.len())
}

/// `sep` is a single character.
pub fn strings_split_as_rune(text: &str, sep: char) -> Vec<String> {
    text.split(sep).map(str::to_string).collect()
}
