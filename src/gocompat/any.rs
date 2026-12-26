//! Go's `any`: `serde_json::Value` for JSON fields and `Bson` for fields of Mongo filters.

use mongodb::bson::{Bson, RawDocumentBuf, doc};
use serde_json::{Number, Value};

use super::bson::{self, DecodeError, RawValue};
use super::error::{self, Error};
use super::json::decode::{DecodeResult, Decoder, Fail, JsonError};
use super::json::encode::write_string;
use super::scalar::unsupported_float;
use super::strconv::{format_fmt_float, format_json_float, parse_float};
use super::{GoValue, MAX_DEPTH};

impl GoValue for Value {
    fn go_type(&self) -> String {
        "interface {}".to_string()
    }

    fn is_zero(&self) -> bool {
        self.is_null()
    }

    fn json_encode(&self, out: &mut Vec<u8>) -> error::Result<()> {
        write_json(self, MAX_DEPTH, out)
    }

    fn json_decode(&mut self, decoder: &mut Decoder<'_>) -> DecodeResult {
        *self = match decoder.peek() {
            b'n' => {
                decoder.take_null();
                Value::Null
            }
            b't' | b'f' => Value::Bool(decoder.literal() == "true"),
            b'"' => Value::String(decoder.string()),
            b'[' => {
                let mut items = Vec::new();
                decoder.array(|decoder| {
                    let mut item = Value::Null;
                    decoder.value(&mut item)?;
                    items.push(item);
                    Ok(())
                })?;
                Value::Array(items)
            }
            b'{' => {
                let mut entries = serde_json::Map::new();
                decoder.object(|decoder, key| {
                    let mut value = Value::Null;
                    decoder.value(&mut value)?;
                    entries.insert(String::from_utf8_lossy(key).into_owned(), value);
                    Ok(())
                })?;
                Value::Object(entries)
            }
            _ => {
                let literal = decoder.literal();
                // Every JSON number is a float64 in Go.
                let number = parse_float(literal, 64).ok().and_then(Number::from_f64);
                if number.is_none() {
                    decoder.save_error(JsonError::Type {
                        value: format!("number {literal}"),
                        go_type: "float64".to_string(),
                        struct_name: String::new(),
                        field: String::new(),
                    });
                }
                number.map_or(Value::Null, Value::Number)
            }
        };
        Ok(())
    }

    fn bson_encode(&self, out: &mut Vec<u8>) -> error::Result<u8> {
        write_bson(&value_to_bson(self, MAX_DEPTH)?, MAX_DEPTH, out)
    }

    /// NaN and infinity are errors, because `Value` cannot hold them.
    fn bson_decode(&mut self, value: RawValue<'_>) -> Result<(), DecodeError> {
        let mut decoded = Bson::Null;
        decoded.bson_decode(value)?;
        check_json_form(&decoded, MAX_DEPTH).map_err(|e| DecodeError::new(e.to_string()))?;
        *self = serde_json::to_value(decoded).map_err(|e| DecodeError::new(e.to_string()))?;
        Ok(())
    }

    fn go_string(&self) -> String {
        match self {
            Value::Null => "<nil>".to_string(),
            Value::String(text) => text.clone(),
            Value::Number(number) => number.as_f64().map_or_else(
                || number.to_string(),
                |value| {
                    if number.is_f64() {
                        format_fmt_float(value, 64)
                    } else {
                        number.to_string()
                    }
                },
            ),
            other => other.to_string(),
        }
    }
}

fn format_number(number: &Number) -> String {
    match number.as_f64() {
        Some(value) if number.is_f64() => format_json_float(value, 64),
        _ => number.to_string(),
    }
}

const ERR_MAX_DEPTH: Error = Error::new("exceeded max depth");

fn enter(levels_left: usize) -> error::Result<usize> {
    levels_left.checked_sub(1).ok_or(ERR_MAX_DEPTH)
}

fn write_json(value: &Value, levels_left: usize, out: &mut Vec<u8>) -> error::Result<()> {
    match value {
        Value::Null => out.extend_from_slice(b"null"),
        Value::Bool(value) => value.json_encode(out)?,
        Value::Number(number) => out.extend_from_slice(format_number(number).as_bytes()),
        Value::String(text) => write_string(out, text.as_bytes()),
        Value::Array(items) => {
            let levels_left = enter(levels_left)?;
            out.push(b'[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                write_json(item, levels_left, out)?;
            }
            out.push(b']');
        }
        Value::Object(entries) => {
            let levels_left = enter(levels_left)?;
            out.push(b'{');
            // serde_json keeps the keys sorted unless its preserve_order feature is on.
            for (i, (key, value)) in entries.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                write_string(out, key.as_bytes());
                out.push(b':');
                write_json(value, levels_left, out)?;
            }
            out.push(b'}');
        }
    }
    Ok(())
}

/// Not through serde, which reads objects such as `{"$oid": ".."}` as extended JSON.
fn value_to_bson(value: &Value, levels_left: usize) -> error::Result<Bson> {
    Ok(match value {
        Value::Null => Bson::Null,
        Value::Bool(value) => Bson::Boolean(*value),
        Value::Number(number) => number_to_bson(number)?,
        Value::String(text) => Bson::String(text.clone()),
        Value::Array(items) => {
            let levels_left = enter(levels_left)?;
            let items = items.iter().map(|item| value_to_bson(item, levels_left));
            Bson::Array(items.collect::<error::Result<_>>()?)
        }
        Value::Object(entries) => {
            let levels_left = enter(levels_left)?;
            let entries = entries
                .iter()
                .map(|(key, value)| Ok((key.clone(), value_to_bson(value, levels_left)?)));
            Bson::Document(entries.collect::<error::Result<_>>()?)
        }
    })
}

fn number_to_bson(number: &Number) -> error::Result<Bson> {
    if let Some(integer) = number.as_i64() {
        return Ok(i32::try_from(integer).map_or(Bson::Int64(integer), Bson::Int32));
    }
    match number.as_f64() {
        Some(double) if number.is_f64() => Ok(Bson::Double(double)),
        _ => Err(Error::from_display(format!("{number} overflows int64"))),
    }
}

fn write_bson(value: &Bson, levels_left: usize, out: &mut Vec<u8>) -> error::Result<u8> {
    match value {
        Bson::Array(items) => {
            let levels_left = enter(levels_left)?;
            bson::write_document(out, |out| {
                for (i, item) in items.iter().enumerate() {
                    bson::write_element_with(out, i.to_string().as_bytes(), |out| {
                        write_bson(item, levels_left, out)
                    })?;
                }
                Ok(())
            })?;
            Ok(bson::ARRAY)
        }
        Bson::Document(entries) => {
            let levels_left = enter(levels_left)?;
            bson::write_document(out, |out| {
                for (key, value) in entries {
                    bson::write_element_with(out, key.as_bytes(), |out| {
                        write_bson(value, levels_left, out)
                    })?;
                }
                Ok(())
            })?;
            Ok(bson::EMBEDDED_DOCUMENT)
        }
        scalar => {
            let wrapper = RawDocumentBuf::try_from(&doc! { "v": scalar.clone() })
                .map_err(Error::from_display)?;
            let mut elements = bson::elements(wrapper.as_bytes()).map_err(Error::from_display)?;
            let Some(first) = elements.next() else {
                return Ok(bson::NULL);
            };
            let (_, value) = first.map_err(Error::from_display)?;
            out.extend_from_slice(value.data);
            Ok(value.element_type)
        }
    }
}

fn check_json_form(value: &Bson, levels_left: usize) -> error::Result<()> {
    match value {
        Bson::Double(double) if !double.is_finite() => Err(unsupported_float(*double)),
        Bson::Array(items) => {
            let levels_left = enter(levels_left)?;
            items
                .iter()
                .try_for_each(|item| check_json_form(item, levels_left))
        }
        Bson::Document(entries) => {
            let levels_left = enter(levels_left)?;
            entries
                .values()
                .try_for_each(|value| check_json_form(value, levels_left))
        }
        _ => Ok(()),
    }
}

impl GoValue for Bson {
    fn go_type(&self) -> String {
        "interface {}".to_string()
    }

    fn is_zero(&self) -> bool {
        matches!(self, Bson::Null)
    }

    fn json_encode(&self, out: &mut Vec<u8>) -> error::Result<()> {
        check_json_form(self, MAX_DEPTH)?;
        serde_json::to_value(self)
            .map_err(Error::from_display)?
            .json_encode(out)
    }

    fn json_decode(&mut self, decoder: &mut Decoder<'_>) -> DecodeResult {
        let mut value = Value::Null;
        value.json_decode(decoder)?;
        *self = value_to_bson(&value, MAX_DEPTH)
            .map_err(|e| Fail::Error(JsonError::Other(e.to_string())))?;
        Ok(())
    }

    fn bson_encode(&self, out: &mut Vec<u8>) -> error::Result<u8> {
        write_bson(self, MAX_DEPTH, out)
    }

    fn bson_decode(&mut self, value: RawValue<'_>) -> Result<(), DecodeError> {
        bson::check_depth(value)?;
        let error = |e: mongodb::bson::error::Error| DecodeError::new(e.to_string());
        let mut wrapper = Vec::new();
        bson::write_document(&mut wrapper, |out| {
            out.extend_from_slice(&[value.element_type, b'v', 0]);
            out.extend_from_slice(value.data);
            Ok(())
        })
        .map_err(|e| DecodeError::new(e.to_string()))?;
        let raw = RawDocumentBuf::from_bytes(wrapper).map_err(error)?;
        let mut document = mongodb::bson::Document::try_from(raw).map_err(error)?;
        *self = document.remove("v").unwrap_or(Bson::Null);
        Ok(())
    }

    fn go_string(&self) -> String {
        self.to_string()
    }
}
