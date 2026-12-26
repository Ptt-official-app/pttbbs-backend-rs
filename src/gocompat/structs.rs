//! Struct handling shared by every type declared with `go_struct!`.

use std::borrow::Cow;

use super::bson::{self, DecodeError, RawValue};
use super::json::decode::{DecodeResult, Decoder, Fail};
use super::json::encode::write_string;
use super::{GoValue, error};

/// A parsed `name,option,...` struct tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    pub name: Cow<'static, str>,
    pub options: Vec<&'static str>,
}

impl Tag {
    fn parse(tag: &'static str, default_name: Cow<'static, str>) -> Self {
        let (name, options) = tag.split_once(',').unwrap_or((tag, ""));
        Tag {
            name: if name.is_empty() {
                default_name
            } else {
                Cow::Borrowed(name)
            },
            options: options.split(',').filter(|o| !o.is_empty()).collect(),
        }
    }

    pub fn has(&self, option: &str) -> bool {
        self.options.contains(&option)
    }
}

/// What the Go struct tags say about one field. `None` stands for the tag `-`.
#[derive(Debug, Clone)]
pub struct Field {
    pub go_name: &'static str,
    pub json: Option<Tag>,
    pub bson: Option<Tag>,
    pub url: Option<Tag>,
    raw: &'static [(&'static str, &'static str)],
}

impl Field {
    pub fn new(go_name: &'static str, raw: &'static [(&'static str, &'static str)]) -> Self {
        let mut field = Field {
            go_name,
            json: None,
            bson: None,
            url: None,
            raw,
        };
        let parse = |key: &str, default_name: Cow<'static, str>| {
            let tag = field.tag(key);
            (tag != "-").then(|| Tag::parse(tag, default_name))
        };
        let json = parse("json", Cow::Borrowed(go_name));
        let bson = parse("bson", Cow::Owned(go_name.to_lowercase()));
        let url = parse("url", Cow::Borrowed(go_name));
        field.json = json;
        field.bson = bson;
        field.url = url;
        field
    }

    /// `reflect.StructTag.Get`.
    pub fn tag(&self, key: &str) -> &'static str {
        self.raw
            .iter()
            .find(|(k, _)| *k == key)
            .map_or("", |(_, value)| value)
    }
}

/// A struct declared with `go_struct!`.
pub trait GoStruct {
    /// `reflect.Type.Name()`.
    fn struct_name(&self) -> &'static str;
    /// `reflect.Type.String()`.
    fn struct_type(&self) -> String;
    fn fields(&self) -> &'static [Field];
    fn field(&self, index: usize) -> &dyn GoValue;
    fn field_mut(&mut self, index: usize) -> &mut dyn GoValue;
}

pub fn is_zero(value: &dyn GoStruct) -> bool {
    (0..value.fields().len()).all(|i| value.field(i).is_zero())
}

pub fn json_encode(value: &dyn GoStruct, out: &mut Vec<u8>) -> error::Result<()> {
    out.push(b'{');
    let mut first = true;
    for (i, meta) in value.fields().iter().enumerate() {
        let Some(tag) = &meta.json else { continue };
        let field = value.field(i);
        if (tag.has("omitempty") && field.is_empty()) || (tag.has("omitzero") && field.is_zero()) {
            continue;
        }
        if !first {
            out.push(b',');
        }
        first = false;
        write_string(out, tag.name.as_bytes());
        out.push(b':');
        field.json_encode(out)?;
    }
    out.push(b'}');
    Ok(())
}

pub fn json_decode(value: &mut dyn GoStruct, decoder: &mut Decoder<'_>) -> DecodeResult {
    if decoder.take_null() {
        return Ok(());
    }
    if decoder.peek() != b'{' {
        return Err(Fail::Mismatch(decoder.describe()));
    }
    let fields = value.fields();
    let struct_name = value.struct_name();
    decoder.object(|decoder, key| {
        let found = fields
            .iter()
            .position(|f| json_name(f).is_some_and(|name| name.as_bytes() == key))
            .or_else(|| {
                let folded = fold_name(key);
                fields.iter().position(|f| {
                    json_name(f).is_some_and(|name| fold_name(name.as_bytes()) == folded)
                })
            });
        let Some(index) = found else {
            decoder.skip_value();
            return Ok(());
        };
        let name = json_name(&fields[index]).unwrap_or_default();
        decoder.in_field(struct_name, name, |decoder| {
            decoder.value(value.field_mut(index))
        })
    })
}

fn json_name(field: &'static Field) -> Option<&'static str> {
    field.json.as_ref().map(|tag| tag.name.as_ref())
}

/// `encoding/json` compares keys after simple case folding. Only two non-ASCII characters fold
/// to ASCII letters, and every field name is ASCII.
fn fold_name(key: &[u8]) -> Vec<u8> {
    let key = String::from_utf8_lossy(key);
    key.chars()
        .map(|c| match c {
            '\u{17f}' => 'S',
            '\u{212a}' => 'K',
            c => c.to_ascii_uppercase(),
        })
        .collect::<String>()
        .into_bytes()
}

pub fn bson_encode(value: &dyn GoStruct, out: &mut Vec<u8>) -> error::Result<u8> {
    bson::write_document(out, |out| {
        for (i, meta) in value.fields().iter().enumerate() {
            let Some(tag) = &meta.bson else { continue };
            let field = value.field(i);
            if tag.has("omitempty") && (field.is_empty() || field.reports_zero()) {
                continue;
            }
            bson::write_element(out, tag.name.as_bytes(), field)?;
        }
        Ok(())
    })?;
    Ok(bson::EMBEDDED_DOCUMENT)
}

/// Zeroing on null needs the concrete type, so the caller handles it and this only reads documents.
pub fn bson_decode(value: &mut dyn GoStruct, raw: RawValue<'_>) -> Result<(), DecodeError> {
    if raw.element_type != bson::EMBEDDED_DOCUMENT {
        return Err(DecodeError::new(format!(
            "cannot decode {} into a {}",
            bson::type_name(raw.element_type),
            value.struct_type()
        )));
    }
    let fields = value.fields();
    let position = |key: &str| {
        fields
            .iter()
            .position(|f| f.bson.as_ref().is_some_and(|tag| tag.name == key))
    };
    for element in bson::elements(raw.data)? {
        let (key, raw_field) = element?;
        let Some(index) = position(&key).or_else(|| position(&key.to_lowercase())) else {
            continue;
        };
        value
            .field_mut(index)
            .bson_decode(raw_field)
            .map_err(|e| e.in_key(&fields[index].bson_name()))?;
    }
    Ok(())
}

impl Field {
    /// The key of this field in MongoDB, or an empty string when it is not stored.
    pub fn bson_name(&self) -> String {
        self.bson
            .as_ref()
            .map_or_else(String::new, |tag| tag.name.to_string())
    }
}
