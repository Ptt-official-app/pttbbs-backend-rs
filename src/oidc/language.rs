//! `golang.org/x/text/language`.

use std::fmt;

use crate::gocompat::bson::{self, DecodeError, RawValue};
use crate::gocompat::error::{Error, Result};
use crate::gocompat::json::decode::{DecodeResult, Decoder, Fail, JsonError};
use crate::gocompat::json::encode::write_string;
use crate::gocompat::{GoValue, Slice};

const ERR_SYNTAX: Error = Error::new("language: tag is not well-formed");

/// A BCP 47 tag in its canonical case. `Default` is `und`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tag(String);

impl Tag {
    /// Checks the form of the tag only; see `docs/differences.md`.
    pub fn parse(text: &str) -> Result<Tag> {
        let mut parts = Vec::new();
        for (i, part) in text.split(['-', '_']).enumerate() {
            let is_alphabetic = part.bytes().all(|c| c.is_ascii_alphabetic());
            let is_well_formed = match i {
                0 => is_alphabetic && matches!(part.len(), 2..=3 | 5..=8),
                _ => part.bytes().all(|c| c.is_ascii_alphanumeric()) && matches!(part.len(), 1..=8),
            };
            if !is_well_formed {
                return Err(ERR_SYNTAX);
            }
            parts.push(match part.len() {
                2 if i > 0 && is_alphabetic => part.to_ascii_uppercase(),
                4 if is_alphabetic => {
                    part[..1].to_ascii_uppercase() + &part[1..].to_ascii_lowercase()
                }
                _ => part.to_ascii_lowercase(),
            });
        }
        let tag = parts.join("-");
        Ok(Tag(if tag == "und" { String::new() } else { tag }))
    }

    pub fn is_root(&self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Display for Tag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.is_root() { "und" } else { &self.0 })
    }
}

/// `oidc.ParseLocales`: leaves out the tags that cannot be parsed.
pub fn parse_locales<'a>(locales: impl IntoIterator<Item = &'a str>) -> Slice<Tag> {
    let tags = locales.into_iter().filter_map(|text| Tag::parse(text).ok());
    tags.filter(|tag| !tag.is_root()).collect()
}

impl GoValue for Tag {
    fn go_type(&self) -> String {
        "language.Tag".to_string()
    }

    fn is_zero(&self) -> bool {
        self.is_root()
    }

    fn is_empty(&self) -> bool {
        false
    }

    fn json_encode(&self, out: &mut Vec<u8>) -> Result<()> {
        write_string(out, self.to_string().as_bytes());
        Ok(())
    }

    fn json_decode(&mut self, decoder: &mut Decoder<'_>) -> DecodeResult {
        if decoder.take_null() {
            return Ok(());
        }
        if decoder.peek() != b'"' {
            return Err(Fail::Mismatch(decoder.describe()));
        }
        let parsed = Tag::parse(&decoder.string());
        *self = parsed.map_err(|e| Fail::Error(JsonError::Other(e.to_string())))?;
        Ok(())
    }

    /// The Go struct has no exported fields, so the driver stores an empty document: the locale of
    /// a user profile is lost.
    fn bson_encode(&self, out: &mut Vec<u8>) -> Result<u8> {
        bson::write_document(out, |_| Ok(()))?;
        Ok(bson::EMBEDDED_DOCUMENT)
    }

    fn bson_decode(&mut self, value: RawValue<'_>) -> std::result::Result<(), DecodeError> {
        match value.element_type {
            bson::EMBEDDED_DOCUMENT => Ok(()),
            _ if value.is_null() => {
                *self = Tag::default();
                Ok(())
            }
            other => Err(DecodeError::new(format!(
                "cannot decode {} into a language.Tag",
                bson::type_name(other)
            ))),
        }
    }

    fn go_string(&self) -> String {
        self.to_string()
    }
}
