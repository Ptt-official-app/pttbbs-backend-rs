//! Go's basic types. `int` is `isize` and `uint` is `usize`, so that they stay distinct from
//! `int64` and `uint64` in error messages and in BSON.

use super::GoValue;
use super::bson::{self, DecodeError, RawValue};
use super::error::{self, Error};
use super::json::decode::{DecodeResult, Decoder, Fail};
use super::json::encode::write_string;
use super::strconv::{
    format_fmt_float, format_json_float, parse_bool, parse_float, parse_int, parse_uint,
};

impl GoValue for bool {
    fn go_type(&self) -> String {
        "bool".to_string()
    }

    fn is_zero(&self) -> bool {
        !*self
    }

    fn json_encode(&self, out: &mut Vec<u8>) -> error::Result<()> {
        out.extend_from_slice(self.go_string().as_bytes());
        Ok(())
    }

    fn json_decode(&mut self, decoder: &mut Decoder<'_>) -> DecodeResult {
        if decoder.take_null() {
            return Ok(());
        }
        match decoder.peek() {
            b't' | b'f' => {
                *self = decoder.literal() == "true";
                Ok(())
            }
            _ => Err(Fail::Mismatch(decoder.describe())),
        }
    }

    fn bson_encode(&self, out: &mut Vec<u8>) -> error::Result<u8> {
        out.push(u8::from(*self));
        Ok(bson::BOOLEAN)
    }

    fn bson_decode(&mut self, value: RawValue<'_>) -> Result<(), DecodeError> {
        *self = bson::decode_bool(value)?;
        Ok(())
    }

    fn form_set(&mut self, value: &str) -> Result<(), String> {
        let value = value.trim();
        *self = parse_bool(if value.is_empty() { "false" } else { value })
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn go_string(&self) -> String {
        self.to_string()
    }
}

impl GoValue for String {
    fn go_type(&self) -> String {
        "string".to_string()
    }

    fn is_zero(&self) -> bool {
        self.is_empty()
    }

    fn json_encode(&self, out: &mut Vec<u8>) -> error::Result<()> {
        write_string(out, self.as_bytes());
        Ok(())
    }

    fn json_decode(&mut self, decoder: &mut Decoder<'_>) -> DecodeResult {
        if decoder.take_null() {
            return Ok(());
        }
        if decoder.peek() != b'"' {
            return Err(Fail::Mismatch(decoder.describe()));
        }
        *self = decoder.string();
        Ok(())
    }

    fn bson_encode(&self, out: &mut Vec<u8>) -> error::Result<u8> {
        bson::write_string(out, self.as_bytes());
        Ok(bson::STRING)
    }

    fn bson_decode(&mut self, value: RawValue<'_>) -> Result<(), DecodeError> {
        *self = super::gostring::decode_utf8(&bson::decode_string(value)?);
        Ok(())
    }

    fn form_set(&mut self, value: &str) -> Result<(), String> {
        *self = value.to_string();
        Ok(())
    }

    fn go_string(&self) -> String {
        self.clone()
    }
}

/// Reads a JSON number, or fails with the description Go uses for the mismatch.
fn json_number<'a>(decoder: &mut Decoder<'a>) -> Result<&'a str, Fail> {
    match decoder.peek() {
        b'-' | b'0'..=b'9' => Ok(decoder.literal()),
        _ => Err(Fail::Mismatch(decoder.describe())),
    }
}

macro_rules! impl_integer {
    ($($ty:ty, $name:literal, $bits:literal, $parse:ident, $wide:ty, $encode_bson:expr;)*) => {$(
        impl GoValue for $ty {
            fn go_type(&self) -> String {
                $name.to_string()
            }

            fn is_zero(&self) -> bool {
                *self == 0
            }

            fn json_encode(&self, out: &mut Vec<u8>) -> error::Result<()> {
                out.extend_from_slice(self.to_string().as_bytes());
                Ok(())
            }

            fn json_decode(&mut self, decoder: &mut Decoder<'_>) -> DecodeResult {
                if decoder.take_null() {
                    return Ok(());
                }
                let literal = json_number(decoder)?;
                *self = $parse(literal, 10, 64)
                    .ok()
                    .and_then(|n| <$ty>::try_from(n).ok())
                    .ok_or_else(|| Fail::Mismatch(format!("number {literal}")))?;
                Ok(())
            }

            fn bson_encode(&self, out: &mut Vec<u8>) -> error::Result<u8> {
                let encode: fn(&mut Vec<u8>, i64) -> u8 = $encode_bson;
                let wide = i64::try_from(*self)
                    .map_err(|_| Error::from_display(format!("{self} overflows int64")))?;
                Ok(encode(out, wide))
            }

            fn bson_decode(&mut self, value: RawValue<'_>) -> Result<(), DecodeError> {
                let wide = bson::decode_int(value)?;
                *self = <$ty>::try_from(wide)
                    .map_err(|_| DecodeError::new(format!("{wide} overflows {}", $name)))?;
                Ok(())
            }

            fn form_set(&mut self, value: &str) -> Result<(), String> {
                let value = value.trim();
                let wide: $wide = $parse(if value.is_empty() { "0" } else { value }, 10, $bits)
                    .map_err(|e| e.to_string())?;
                *self = wide as $ty;
                Ok(())
            }

            fn go_string(&self) -> String {
                self.to_string()
            }
        }

        impl super::MapKey for $ty {
            fn to_key(&self) -> String {
                self.to_string()
            }

            fn from_key(key: &str) -> Option<Self> {
                $parse(key, 10, 64).ok().and_then(|n| <$ty>::try_from(n).ok())
            }
        }
    )*};
}

impl_integer! {
    isize, "int", 0, parse_int, i64, bson::write_smallest_int;
    i8, "int8", 8, parse_int, i64, bson::write_smallest_int;
    i16, "int16", 16, parse_int, i64, bson::write_smallest_int;
    i32, "int32", 32, parse_int, i64, bson::write_smallest_int;
    i64, "int64", 64, parse_int, i64, bson::write_int64;
    usize, "uint", 0, parse_uint, u64, bson::write_int64;
    u8, "uint8", 8, parse_uint, u64, bson::write_smallest_int;
    u16, "uint16", 16, parse_uint, u64, bson::write_smallest_int;
    u32, "uint32", 32, parse_uint, u64, bson::write_int64;
    u64, "uint64", 64, parse_uint, u64, bson::write_int64;
}

/// `json.UnsupportedValueError`.
pub(crate) fn unsupported_float(value: f64) -> Error {
    let value = format_fmt_float(value, 64);
    Error::from_display(format!("json: unsupported value: {value}"))
}

macro_rules! impl_float {
    ($($ty:ty, $name:literal, $bits:literal, $decode_bson:path;)*) => {$(
        impl GoValue for $ty {
            fn go_type(&self) -> String {
                $name.to_string()
            }

            fn is_zero(&self) -> bool {
                // reflect.Value.IsZero compares the bits, so negative zero is not zero.
                self.to_bits() == 0
            }

            fn is_empty(&self) -> bool {
                *self == 0.0
            }

            fn json_encode(&self, out: &mut Vec<u8>) -> error::Result<()> {
                if !self.is_finite() {
                    return Err(unsupported_float(f64::from(*self)));
                }
                out.extend_from_slice(format_json_float(f64::from(*self), $bits).as_bytes());
                Ok(())
            }

            fn json_decode(&mut self, decoder: &mut Decoder<'_>) -> DecodeResult {
                if decoder.take_null() {
                    return Ok(());
                }
                let literal = json_number(decoder)?;
                *self = parse_float(literal, $bits)
                    .map_err(|_| Fail::Mismatch(format!("number {literal}")))? as $ty;
                Ok(())
            }

            fn bson_encode(&self, out: &mut Vec<u8>) -> error::Result<u8> {
                out.extend_from_slice(&f64::from(*self).to_le_bytes());
                Ok(bson::DOUBLE)
            }

            fn bson_decode(&mut self, value: RawValue<'_>) -> Result<(), DecodeError> {
                *self = $decode_bson(value)?;
                Ok(())
            }

            fn form_set(&mut self, value: &str) -> Result<(), String> {
                let value = value.trim();
                *self = parse_float(if value.is_empty() { "0.0" } else { value }, $bits)
                    .map_err(|e| e.to_string())? as $ty;
                Ok(())
            }

            fn go_string(&self) -> String {
                format_fmt_float(f64::from(*self), $bits)
            }
        }
    )*};
}

impl_float! {
    f32, "float32", 32, bson::decode_float32;
    f64, "float64", 64, bson::decode_float;
}
