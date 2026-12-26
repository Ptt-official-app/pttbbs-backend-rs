//! Go strings that may hold invalid UTF-8.

use std::fmt;

use super::bson::{self, DecodeError, RawValue};
use super::json::decode::{DecodeResult, Decoder};
use super::json::encode::write_string;
use super::{GoValue, MapKey, error};

/// A Go `string` for the fields that can hold arbitrary bytes. Go stores and forwards them
/// unchanged, which `String` cannot do. Fields that are always UTF-8 use `String`.
#[derive(Clone, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GoString(Vec<u8>);

impl GoString {
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// The text with every invalid byte replaced by U+FFFD, as Go does when ranging over it.
    pub fn to_text(&self) -> String {
        decode_utf8(&self.0)
    }
}

impl std::ops::AddAssign<&GoString> for GoString {
    fn add_assign(&mut self, other: &GoString) {
        self.0.extend_from_slice(&other.0);
    }
}

/// Decodes UTF-8 the way Go does: one U+FFFD for each invalid byte.
pub fn decode_utf8(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    for chunk in bytes.utf8_chunks() {
        out.push_str(chunk.valid());
        out.extend(chunk.invalid().iter().map(|_| '\u{fffd}'));
    }
    out
}

impl From<&str> for GoString {
    fn from(value: &str) -> Self {
        GoString(value.as_bytes().to_vec())
    }
}

impl From<String> for GoString {
    fn from(value: String) -> Self {
        GoString(value.into_bytes())
    }
}

impl From<Vec<u8>> for GoString {
    fn from(value: Vec<u8>) -> Self {
        GoString(value)
    }
}

impl From<&[u8]> for GoString {
    fn from(value: &[u8]) -> Self {
        GoString(value.to_vec())
    }
}

impl PartialEq<str> for GoString {
    fn eq(&self, other: &str) -> bool {
        self.0 == other.as_bytes()
    }
}

impl PartialEq<&str> for GoString {
    fn eq(&self, other: &&str) -> bool {
        self.0 == other.as_bytes()
    }
}

impl fmt::Display for GoString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_text())
    }
}

impl fmt::Debug for GoString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\"{}\"", self.0.escape_ascii())
    }
}

impl GoValue for GoString {
    fn go_type(&self) -> String {
        "string".to_string()
    }

    fn is_zero(&self) -> bool {
        self.0.is_empty()
    }

    fn json_encode(&self, out: &mut Vec<u8>) -> error::Result<()> {
        write_string(out, &self.0);
        Ok(())
    }

    fn json_decode(&mut self, decoder: &mut Decoder<'_>) -> DecodeResult {
        let mut text = self.to_text();
        text.json_decode(decoder)?;
        self.0 = text.into_bytes();
        Ok(())
    }

    fn bson_encode(&self, out: &mut Vec<u8>) -> error::Result<u8> {
        bson::write_string(out, &self.0);
        Ok(bson::STRING)
    }

    fn bson_decode(&mut self, value: RawValue<'_>) -> Result<(), DecodeError> {
        self.0 = bson::decode_string(value)?;
        Ok(())
    }

    fn form_set(&mut self, value: &str) -> Result<(), String> {
        self.0 = value.as_bytes().to_vec();
        Ok(())
    }

    fn go_string(&self) -> String {
        self.to_text()
    }
}

impl MapKey for GoString {
    fn to_key(&self) -> String {
        self.to_text()
    }

    fn from_key(key: &str) -> Option<Self> {
        Some(key.into())
    }
}
