//! Go semantics that are visible outside the process: `encoding/json`, gin binding, the BSON
//! codec of mongo-driver and go-querystring.
//!
//! Declare types with [`go_struct!`](crate::go_struct) and [`go_newtype!`](crate::go_newtype),
//! copying the Go names and tags; everything here works on the resulting [`GoValue`]s.

pub mod any;
pub mod base64;
pub mod binding;
pub mod bson;
pub mod containers;
pub mod error;
pub mod gostring;
pub mod json;
pub mod jwt;
mod macros;
pub mod panic;
pub mod pem;
pub mod query;
pub mod scalar;
pub mod strconv;
pub mod structs;
pub mod time;
pub mod validate;

#[cfg(test)]
mod tests;

pub use containers::{Bytes, Map, MapKey, Slice};
pub use error::Error;
pub use gostring::GoString;
pub use structs::{Field, GoStruct, Tag};
pub use time::{Duration, Time};

use json::decode::{DecodeResult, Decoder};

/// How many levels of arrays and objects a value may have. Encoding, copying and dropping a value
/// recurse, and a stack overflow ends the whole process, while Go grows the stack. MongoDB stores
/// at most 100 levels.
pub const MAX_DEPTH: usize = 128;

/// A value of a Go type. The trait is object safe so that struct handling is written once, on
/// `&dyn GoValue` fields, instead of being expanded by the macro for every struct.
pub trait GoValue {
    /// `reflect.Type.String()`, for example `[]types.NanoTS`. Appears in error messages.
    fn go_type(&self) -> String;

    /// `reflect.Value.IsZero()`: used by `omitzero` and `binding:"required"`.
    fn is_zero(&self) -> bool;

    /// What `omitempty` skips. Structs are never empty.
    fn is_empty(&self) -> bool {
        self.is_zero()
    }

    /// The result of the type's `IsZero()` method, if it has one. BSON and go-querystring ask it
    /// for `omitempty`; `encoding/json` does not.
    fn reports_zero(&self) -> bool {
        false
    }

    /// Fails like `json.Marshal`. What `out` holds after an error must not be used.
    fn json_encode(&self, out: &mut Vec<u8>) -> error::Result<()>;

    /// Decodes the value the decoder is positioned at.
    /// Returning `Fail::Mismatch` lets the decoder record the error under this value's type.
    fn json_decode(&mut self, decoder: &mut Decoder<'_>) -> DecodeResult;

    /// Appends the BSON value to `out` and returns its element type. Fails like `bson.Marshal`;
    /// what `out` holds after an error must not be used.
    fn bson_encode(&self, out: &mut Vec<u8>) -> error::Result<u8>;

    fn bson_decode(&mut self, value: bson::RawValue<'_>) -> Result<(), bson::DecodeError>;

    /// gin's `setWithProperType`: assigns one form, query or path value.
    fn form_set(&mut self, _value: &str) -> Result<(), String> {
        Err("unknown type".to_string())
    }

    /// gin's `setSlice`. `None` means the type is not a slice and takes the first value only.
    fn form_set_all(&mut self, _values: &[String]) -> Option<Result<(), String>> {
        None
    }

    /// `fmt.Sprint(v)`, used for query strings.
    fn go_string(&self) -> String;

    /// The values go-querystring adds for a slice. `None` means the type is not a slice.
    fn query_items(&self) -> Option<Vec<String>> {
        None
    }

    /// The struct behind this value, looking through a non-nil pointer.
    fn as_struct(&self) -> Option<&dyn GoStruct> {
        None
    }

    /// The struct behind this value for form binding; a nil pointer is allocated first.
    fn with_struct_mut(
        &mut self,
        _visit: &mut dyn FnMut(&mut dyn GoStruct) -> Result<bool, String>,
    ) -> Option<Result<bool, String>> {
        None
    }
}

/// The Go package name of a Rust module path, used to print `package.Type`.
pub fn package_name(module_path: &str) -> &str {
    let mut segments = module_path.split("::").skip(1);
    let first = segments.next().unwrap_or("main");
    match (first, segments.next()) {
        ("pttbbs", Some("ptt")) => segments.next().unwrap_or("ptt"),
        ("pttbbs" | "gocompat" | "oidc", Some(package)) => package,
        // The binary has no tests, so the Go package `main` is a module of the library.
        ("app", _) => "main",
        _ => first,
    }
}
