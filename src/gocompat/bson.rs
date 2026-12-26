//! The default codecs of mongo-driver v1.17.
//!
//! Works on raw bytes because the types the Go driver picks, and the invalid UTF-8 it lets
//! through in strings, cannot be expressed through serde.

use std::fmt;

use mongodb::bson::{Bson, Document, RawDocument, RawDocumentBuf};

use super::error::{self, Error};
use super::gostring::decode_utf8;
use super::{GoValue, MAX_DEPTH};

pub const DOUBLE: u8 = 0x01;
pub const STRING: u8 = 0x02;
pub const EMBEDDED_DOCUMENT: u8 = 0x03;
pub const ARRAY: u8 = 0x04;
pub const BINARY: u8 = 0x05;
pub const UNDEFINED: u8 = 0x06;
pub const OBJECT_ID: u8 = 0x07;
pub const BOOLEAN: u8 = 0x08;
pub const DATE_TIME: u8 = 0x09;
pub const NULL: u8 = 0x0a;
pub const REGEX: u8 = 0x0b;
pub const DB_POINTER: u8 = 0x0c;
pub const JAVASCRIPT: u8 = 0x0d;
pub const SYMBOL: u8 = 0x0e;
pub const CODE_WITH_SCOPE: u8 = 0x0f;
pub const INT32: u8 = 0x10;
pub const TIMESTAMP: u8 = 0x11;
pub const INT64: u8 = 0x12;
pub const DECIMAL128: u8 = 0x13;
pub const MIN_KEY: u8 = 0xff;
pub const MAX_KEY: u8 = 0x7f;

/// `bsoncodec.DecodeError`: the failing key path and the reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodeError {
    keys: Vec<String>,
    message: String,
}

impl DecodeError {
    pub fn new(message: impl Into<String>) -> Self {
        DecodeError {
            keys: Vec::new(),
            message: message.into(),
        }
    }

    pub(crate) fn in_key(mut self, key: &str) -> Self {
        self.keys.insert(0, key.to_string());
        self
    }
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.keys.is_empty() {
            f.write_str(&self.message)
        } else {
            write!(
                f,
                "error decoding key {}: {}",
                self.keys.join("."),
                self.message
            )
        }
    }
}

impl std::error::Error for DecodeError {}

/// `bson.Marshal`. The value must be a struct or a map.
pub fn to_raw_document(value: &dyn GoValue) -> error::Result<RawDocumentBuf> {
    let mut out = Vec::new();
    if value.bson_encode(&mut out)? != EMBEDDED_DOCUMENT {
        return Err(Error::new(
            "WriteNull can only write while positioned on a Element or Value but is positioned on a TopLevel",
        ));
    }
    RawDocumentBuf::from_bytes(out).map_err(Error::from_display)
}

/// The encoded value as a `Document`, for building queries and updates.
/// Fails when a string is not valid UTF-8; use [`to_raw_document`] for such documents.
pub fn to_document(value: &dyn GoValue) -> error::Result<Document> {
    Document::try_from(to_raw_document(value)?).map_err(Error::from_display)
}

/// The encoded value as a `Bson`, for one operand of a query such as `{"_id": {"$in": ...}}`.
pub fn to_bson(value: &dyn GoValue) -> error::Result<Bson> {
    let mut wrapper = Vec::new();
    write_document(&mut wrapper, |out| write_element(out, b"v", value))?;
    let raw = RawDocumentBuf::from_bytes(wrapper).map_err(Error::from_display)?;
    let mut document = Document::try_from(raw).map_err(Error::from_display)?;
    Ok(document.remove("v").unwrap_or(Bson::Null))
}

/// `bson.Unmarshal`.
pub fn from_raw_document<T: GoValue + Default>(document: &RawDocument) -> Result<T, DecodeError> {
    let mut value = T::default();
    value.bson_decode(RawValue {
        element_type: EMBEDDED_DOCUMENT,
        data: document.as_bytes(),
    })?;
    Ok(value)
}

/// `bson.Unmarshal` of a document that is already parsed.
pub fn from_document<T: GoValue + Default>(document: &Document) -> Result<T, DecodeError> {
    let raw = RawDocumentBuf::try_from(document).map_err(|e| DecodeError::new(e.to_string()))?;
    from_raw_document(&raw)
}

pub fn write_document(
    out: &mut Vec<u8>,
    write_elements: impl FnOnce(&mut Vec<u8>) -> error::Result<()>,
) -> error::Result<()> {
    let start = out.len();
    out.extend_from_slice(&[0; 4]);
    write_elements(out)?;
    out.push(0);
    let length = (out.len() - start) as i32;
    out[start..start + 4].copy_from_slice(&length.to_le_bytes());
    Ok(())
}

pub fn write_element(out: &mut Vec<u8>, key: &[u8], value: &dyn GoValue) -> error::Result<()> {
    write_element_with(out, key, |out| value.bson_encode(out))
}

/// `write_value` appends the value and returns its element type.
pub fn write_element_with(
    out: &mut Vec<u8>,
    key: &[u8],
    write_value: impl FnOnce(&mut Vec<u8>) -> error::Result<u8>,
) -> error::Result<()> {
    if key.contains(&0) {
        return Err(Error::new("BSON element key cannot contain null bytes"));
    }
    let type_position = out.len();
    out.push(0);
    out.extend_from_slice(key);
    out.push(0);
    let element_type = write_value(out)?;
    out[type_position] = element_type;
    Ok(())
}

pub fn write_string(out: &mut Vec<u8>, text: &[u8]) {
    out.extend_from_slice(&(text.len() as i32 + 1).to_le_bytes());
    out.extend_from_slice(text);
    out.push(0);
}

pub fn write_binary(out: &mut Vec<u8>, data: &[u8]) {
    out.extend_from_slice(&(data.len() as i32).to_le_bytes());
    out.push(0);
    out.extend_from_slice(data);
}

/// Writes an int32 when the value fits, as the driver does for Go's `int`.
pub fn write_smallest_int(out: &mut Vec<u8>, value: i64) -> u8 {
    match i32::try_from(value) {
        Ok(small) => {
            out.extend_from_slice(&small.to_le_bytes());
            INT32
        }
        Err(_) => write_int64(out, value),
    }
}

pub fn write_int64(out: &mut Vec<u8>, value: i64) -> u8 {
    out.extend_from_slice(&value.to_le_bytes());
    INT64
}

/// Fails when documents and arrays are nested deeper than [`MAX_DEPTH`].
pub fn check_depth(value: RawValue<'_>) -> Result<(), DecodeError> {
    check_levels(value, MAX_DEPTH)
}

fn check_levels(value: RawValue<'_>, levels_left: usize) -> Result<(), DecodeError> {
    let document = match value.element_type {
        EMBEDDED_DOCUMENT | ARRAY => value.data,
        // The length, the code as a string, and then the document with the scope.
        CODE_WITH_SCOPE => {
            let code = value.data.get(4..).ok_or_else(corrupt)?;
            let scope = value_length(STRING, code).ok_or_else(corrupt)?;
            code.get(scope..).ok_or_else(corrupt)?
        }
        _ => return Ok(()),
    };
    let levels_left = levels_left
        .checked_sub(1)
        .ok_or_else(|| DecodeError::new("exceeded max depth"))?;
    for element in elements(document)? {
        check_levels(element?.1, levels_left)?;
    }
    Ok(())
}

/// One BSON value: its element type and its bytes.
#[derive(Debug, Clone, Copy)]
pub struct RawValue<'a> {
    pub element_type: u8,
    pub data: &'a [u8],
}

impl RawValue<'_> {
    pub fn is_null(&self) -> bool {
        matches!(self.element_type, NULL | UNDEFINED)
    }

    pub fn as_i32(&self) -> i32 {
        i32::from_le_bytes(fixed(self.data))
    }

    pub fn as_i64(&self) -> i64 {
        i64::from_le_bytes(fixed(self.data))
    }

    pub fn as_f64(&self) -> f64 {
        f64::from_le_bytes(fixed(self.data))
    }

    pub fn as_bool(&self) -> bool {
        self.data.first().is_some_and(|b| *b != 0)
    }
}

/// Fixed-size values are cut to their size by `elements`, so the padding never shows.
fn fixed<const N: usize>(data: &[u8]) -> [u8; N] {
    let mut out = [0; N];
    let length = data.len().min(N);
    out[..length].copy_from_slice(&data[..length]);
    out
}

/// Iterates over the elements of a document or an array.
pub fn elements(document: &[u8]) -> Result<Elements<'_>, DecodeError> {
    let length = document
        .first_chunk::<4>()
        .and_then(|head| usize::try_from(i32::from_le_bytes(*head)).ok())
        .filter(|length| (5..=document.len()).contains(length))
        .ok_or_else(corrupt)?;
    Ok(Elements {
        rest: &document[4..length - 1],
    })
}

fn corrupt() -> DecodeError {
    DecodeError::new("invalid document length")
}

pub struct Elements<'a> {
    rest: &'a [u8],
}

impl<'a> Elements<'a> {
    fn read(&mut self) -> Result<(String, RawValue<'a>), DecodeError> {
        let element_type = self.rest[0];
        let key_end = cstring_end(&self.rest[1..]).ok_or_else(corrupt)?;
        let key = decode_utf8(&self.rest[1..1 + key_end]);
        let value = &self.rest[key_end + 2..];
        let length = value_length(element_type, value)
            .filter(|length| *length <= value.len())
            .ok_or_else(corrupt)?;
        let (data, rest) = value.split_at(length);
        self.rest = rest;
        Ok((key, RawValue { element_type, data }))
    }
}

impl<'a> Iterator for Elements<'a> {
    type Item = Result<(String, RawValue<'a>), DecodeError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.rest.is_empty() {
            return None;
        }
        let element = self.read();
        if element.is_err() {
            self.rest = &[];
        }
        Some(element)
    }
}

fn cstring_end(data: &[u8]) -> Option<usize> {
    data.iter().position(|b| *b == 0)
}

fn value_length(element_type: u8, value: &[u8]) -> Option<usize> {
    let prefix = || {
        value
            .first_chunk::<4>()
            .and_then(|head| usize::try_from(i32::from_le_bytes(*head)).ok())
    };
    match element_type {
        UNDEFINED | NULL | MIN_KEY | MAX_KEY => Some(0),
        BOOLEAN => Some(1),
        INT32 => Some(4),
        DOUBLE | DATE_TIME | TIMESTAMP | INT64 => Some(8),
        OBJECT_ID => Some(12),
        DECIMAL128 => Some(16),
        STRING | JAVASCRIPT | SYMBOL => prefix()?.checked_add(4),
        EMBEDDED_DOCUMENT | ARRAY | CODE_WITH_SCOPE => prefix(),
        BINARY => prefix()?.checked_add(5),
        DB_POINTER => prefix()?.checked_add(16),
        REGEX => {
            let pattern = cstring_end(value)?;
            let options = cstring_end(&value[pattern + 1..])?;
            Some(pattern + options + 2)
        }
        _ => None,
    }
}

/// `bsontype.Type.String()`.
pub fn type_name(element_type: u8) -> &'static str {
    match element_type {
        DOUBLE => "double",
        STRING => "string",
        EMBEDDED_DOCUMENT => "embedded document",
        ARRAY => "array",
        BINARY => "binary",
        UNDEFINED => "undefined",
        OBJECT_ID => "objectID",
        BOOLEAN => "boolean",
        DATE_TIME => "UTC datetime",
        NULL => "null",
        REGEX => "regex",
        DB_POINTER => "dbPointer",
        JAVASCRIPT => "javascript",
        SYMBOL => "symbol",
        CODE_WITH_SCOPE => "code with scope",
        INT32 => "32-bit integer",
        TIMESTAMP => "timestamp",
        INT64 => "64-bit integer",
        DECIMAL128 => "128-bit decimal",
        MIN_KEY => "min key",
        MAX_KEY => "max key",
        _ => "invalid",
    }
}

fn string_bytes(data: &[u8]) -> &[u8] {
    data.get(4..data.len().saturating_sub(1))
        .unwrap_or_default()
}

fn binary_bytes<'a>(data: &'a [u8], target: &str) -> Result<&'a [u8], DecodeError> {
    let subtype = data.get(4).copied().unwrap_or_default();
    match subtype {
        0 => Ok(&data[5..]),
        // The old subtype repeats the length before the bytes.
        2 => Ok(data.get(9..).unwrap_or_default()),
        _ => Err(DecodeError::new(format!(
            "only binary values with subtype 0x00 or 0x02 can be decoded into {target}, but got subtype {subtype}"
        ))),
    }
}

pub fn decode_string(value: RawValue<'_>) -> Result<Vec<u8>, DecodeError> {
    match value.element_type {
        STRING | SYMBOL => Ok(string_bytes(value.data).to_vec()),
        OBJECT_ID => Ok(value
            .data
            .iter()
            .flat_map(|b| format!("{b:02x}").into_bytes())
            .collect()),
        BINARY => binary_bytes(value.data, "string").map(<[u8]>::to_vec),
        NULL | UNDEFINED => Ok(Vec::new()),
        other => Err(DecodeError::new(format!(
            "cannot decode {} into a string type",
            type_name(other)
        ))),
    }
}

/// Returns None for null, which becomes a nil slice.
pub fn decode_bytes(value: RawValue<'_>) -> Result<Option<Vec<u8>>, DecodeError> {
    match value.element_type {
        STRING | SYMBOL => Ok(Some(string_bytes(value.data).to_vec())),
        BINARY => binary_bytes(value.data, "[]byte").map(|b| Some(b.to_vec())),
        NULL | UNDEFINED => Ok(None),
        other => Err(DecodeError::new(format!(
            "cannot decode {} into a []byte",
            type_name(other)
        ))),
    }
}

const CANNOT_TRUNCATE: &str =
    "float64 can only be truncated to a lower precision type when truncation is enabled";

pub fn decode_int(value: RawValue<'_>) -> Result<i64, DecodeError> {
    match value.element_type {
        INT32 => Ok(i64::from(value.as_i32())),
        INT64 => Ok(value.as_i64()),
        DOUBLE => {
            let double = value.as_f64();
            if double.floor() != double {
                return Err(DecodeError::new(CANNOT_TRUNCATE));
            }
            if double > i64::MAX as f64 {
                return Err(DecodeError::new(format!(
                    "{} overflows int64",
                    super::strconv::format_fmt_float(double, 64)
                )));
            }
            Ok(double as i64)
        }
        BOOLEAN => Ok(i64::from(value.as_bool())),
        NULL | UNDEFINED => Ok(0),
        other => Err(DecodeError::new(format!(
            "cannot decode {} into an integer type",
            type_name(other)
        ))),
    }
}

pub fn decode_float(value: RawValue<'_>) -> Result<f64, DecodeError> {
    match value.element_type {
        INT32 => Ok(f64::from(value.as_i32())),
        INT64 => Ok(value.as_i64() as f64),
        DOUBLE => Ok(value.as_f64()),
        BOOLEAN => Ok(f64::from(u8::from(value.as_bool()))),
        NULL | UNDEFINED => Ok(0.0),
        other => Err(DecodeError::new(format!(
            "cannot decode {} into a float32 or float64 type",
            type_name(other)
        ))),
    }
}

pub fn decode_float32(value: RawValue<'_>) -> Result<f32, DecodeError> {
    let double = decode_float(value)?;
    if f64::from(double as f32) != double {
        return Err(DecodeError::new(CANNOT_TRUNCATE));
    }
    Ok(double as f32)
}

pub fn decode_bool(value: RawValue<'_>) -> Result<bool, DecodeError> {
    match value.element_type {
        INT32 => Ok(value.as_i32() != 0),
        INT64 => Ok(value.as_i64() != 0),
        DOUBLE => Ok(value.as_f64() != 0.0),
        BOOLEAN => Ok(value.as_bool()),
        NULL | UNDEFINED => Ok(false),
        other => Err(DecodeError::new(format!(
            "cannot decode {} into a boolean",
            type_name(other)
        ))),
    }
}
