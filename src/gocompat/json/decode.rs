//! `encoding/json` decoding. The input has passed the scanner, so token access cannot fail.

use std::fmt;

use super::super::gostring::decode_utf8;
use super::super::{GoValue, MAX_DEPTH};
use super::scanner::{ScanError, first_value_end, invalid_character, is_space};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JsonError {
    /// `io.EOF`: the stream holds no value.
    Eof,
    /// `io.ErrUnexpectedEOF`: the stream ends inside a value.
    UnexpectedEof,
    Syntax(String),
    /// `json.UnmarshalTypeError`.
    Type {
        value: String,
        go_type: String,
        struct_name: String,
        field: String,
    },
    Other(String),
}

impl fmt::Display for JsonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            JsonError::Eof => f.write_str("EOF"),
            JsonError::UnexpectedEof => f.write_str("unexpected EOF"),
            JsonError::Syntax(message) | JsonError::Other(message) => f.write_str(message),
            JsonError::Type {
                value,
                go_type,
                struct_name,
                field,
            } if struct_name.is_empty() && field.is_empty() => write!(
                f,
                "json: cannot unmarshal {value} into Go value of type {go_type}"
            ),
            JsonError::Type {
                value,
                go_type,
                struct_name,
                field,
            } => write!(
                f,
                "json: cannot unmarshal {value} into Go struct field {struct_name}.{field} of type {go_type}"
            ),
        }
    }
}

impl std::error::Error for JsonError {}

pub enum Fail {
    /// The JSON value (`string`, `number 300`, ...) does not fit the target. Decoding goes on
    /// and the first such error is reported at the end, as in Go.
    Mismatch(String),
    /// Decoding stops here.
    Error(JsonError),
}

pub type DecodeResult = Result<(), Fail>;

pub struct Decoder<'a> {
    data: &'a [u8],
    pos: usize,
    saved_error: Option<JsonError>,
    struct_name: &'static str,
    field_stack: Vec<&'static str>,
    has_context: bool,
    depth: usize,
}

/// `json.Unmarshal`.
pub fn from_slice(data: &[u8], target: &mut dyn GoValue) -> Result<(), JsonError> {
    let end = first_value_end(data).map_err(|e| match e {
        ScanError::End => truncated(data),
        ScanError::Syntax(message) => JsonError::Syntax(message),
    })?;
    if let Some(&c) = data[end..].iter().find(|c| !is_space(**c)) {
        return Err(JsonError::Syntax(invalid_character(
            c,
            "after top-level value",
        )));
    }
    decode(&data[..end], target)
}

/// Go ends its input with a space, so a value that is cut inside a number, a literal or an escape
/// gets an error about that space.
fn truncated(data: &[u8]) -> JsonError {
    match first_value_end(&[data, b" "].concat()) {
        Err(ScanError::Syntax(message)) => JsonError::Syntax(message),
        _ => JsonError::Syntax("unexpected end of JSON input".to_string()),
    }
}

/// `json.NewDecoder(body).Decode`: reads the first value and ignores what follows it.
pub fn from_stream(data: &[u8], target: &mut dyn GoValue) -> Result<(), JsonError> {
    let end = first_value_end(data).map_err(|e| match e {
        ScanError::End if data.iter().all(|c| is_space(*c)) => JsonError::Eof,
        ScanError::End => JsonError::UnexpectedEof,
        ScanError::Syntax(message) => JsonError::Syntax(message),
    })?;
    decode(&data[..end], target)
}

/// How much of the stream [`from_stream`] has taken in Go, where it reads ahead. The rest is still
/// there for the next reader of the stream.
pub fn stream_read_length(data: &[u8]) -> usize {
    const MIN_READ: usize = 512;
    let mut buffer = MIN_READ;
    while buffer < data.len() {
        match first_value_end(&data[..buffer]) {
            Err(ScanError::End) => buffer = 2 * buffer + MIN_READ,
            _ => return buffer,
        }
    }
    data.len()
}

fn decode(data: &[u8], target: &mut dyn GoValue) -> Result<(), JsonError> {
    let mut decoder = Decoder {
        data,
        pos: 0,
        saved_error: None,
        struct_name: "",
        field_stack: Vec::new(),
        has_context: false,
        depth: 0,
    };
    match decoder.value(target) {
        Err(Fail::Error(error)) => Err(error),
        Err(Fail::Mismatch(value)) => Err(JsonError::Other(value)),
        Ok(()) => decoder.saved_error.map_or(Ok(()), Err),
    }
}

impl<'a> Decoder<'a> {
    pub fn value(&mut self, target: &mut dyn GoValue) -> DecodeResult {
        self.skip_space();
        let start = self.pos;
        match target.json_decode(self) {
            Err(Fail::Mismatch(value)) => {
                let error = JsonError::Type {
                    value,
                    go_type: target.go_type(),
                    struct_name: String::new(),
                    field: String::new(),
                };
                self.save_error(error);
                self.pos = start;
                self.skip_value();
                Ok(())
            }
            Err(Fail::Error(error)) if !self.has_context => {
                self.has_context = true;
                Err(Fail::Error(self.add_context(error)))
            }
            result => result,
        }
    }

    /// Records an error without stopping. Only the first one is kept.
    pub fn save_error(&mut self, error: JsonError) {
        if self.saved_error.is_none() {
            self.saved_error = Some(self.add_context(error));
        }
    }

    fn add_context(&self, error: JsonError) -> JsonError {
        match error {
            JsonError::Type {
                value,
                go_type,
                field,
                ..
            } if !self.field_stack.is_empty() => {
                let mut path = self.field_stack.join(".");
                if !field.is_empty() {
                    path.push('.');
                    path.push_str(&field);
                }
                JsonError::Type {
                    value,
                    go_type,
                    struct_name: self.struct_name.to_string(),
                    field: path,
                }
            }
            error => error,
        }
    }

    pub(crate) fn in_field(
        &mut self,
        struct_name: &'static str,
        field: &'static str,
        decode: impl FnOnce(&mut Self) -> DecodeResult,
    ) -> DecodeResult {
        let outer = std::mem::replace(&mut self.struct_name, struct_name);
        self.field_stack.push(field);
        let result = decode(self);
        self.field_stack.pop();
        self.struct_name = outer;
        result
    }

    fn skip_space(&mut self) {
        while self.data.get(self.pos).is_some_and(|c| is_space(*c)) {
            self.pos += 1;
        }
    }

    /// The first byte of the current value or token.
    pub fn peek(&mut self) -> u8 {
        self.skip_space();
        self.data.get(self.pos).copied().unwrap_or_default()
    }

    /// Consumes a `null` if the current value is one.
    pub fn take_null(&mut self) -> bool {
        let is_null = self.peek() == b'n';
        if is_null {
            self.pos += 4;
        }
        is_null
    }

    /// The name Go gives the kind of the current value in error messages.
    pub fn describe(&mut self) -> String {
        match self.peek() {
            b'{' => "object",
            b'[' => "array",
            b'"' => "string",
            b't' | b'f' => "bool",
            b'n' => "null",
            _ => "number",
        }
        .to_string()
    }

    /// Consumes the current value and returns its text.
    pub fn raw_value(&mut self) -> &'a [u8] {
        self.skip_space();
        let start = self.pos;
        self.skip_value();
        &self.data[start..self.pos]
    }

    pub fn skip_value(&mut self) {
        self.pos = match first_value_end(&self.data[self.pos..]) {
            Ok(length) => self.pos + length,
            Err(_) => self.data.len(),
        };
    }

    /// Consumes a number, `true` or `false` and returns its text.
    pub fn literal(&mut self) -> &'a str {
        std::str::from_utf8(self.raw_value()).unwrap_or_default()
    }

    /// Consumes a string and returns its decoded value.
    pub fn string(&mut self) -> String {
        unquote(self.raw_value())
    }

    /// Consumes the bracket. Go only stops at 10,000 levels, which the scanner checks.
    fn open(&mut self) -> DecodeResult {
        let bracket = self.peek();
        self.pos += 1;
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(Fail::Error(JsonError::Syntax(invalid_character(
                bracket,
                "exceeded max depth",
            ))));
        }
        Ok(())
    }

    fn close(&mut self) {
        self.pos += 1;
        self.depth -= 1;
    }

    /// Calls `element` with the decoder at each element of the current array.
    pub fn array(&mut self, mut element: impl FnMut(&mut Self) -> DecodeResult) -> DecodeResult {
        self.open()?;
        while self.peek() != b']' {
            element(self)?;
            if self.peek() == b',' {
                self.pos += 1;
            }
        }
        self.close();
        Ok(())
    }

    /// Calls `member` with each decoded key, the decoder at its value.
    pub fn object(
        &mut self,
        mut member: impl FnMut(&mut Self, &[u8]) -> DecodeResult,
    ) -> DecodeResult {
        self.open()?;
        while self.peek() != b'}' {
            let key = self.string();
            if self.peek() == b':' {
                self.pos += 1;
            }
            self.skip_space();
            member(self, key.as_bytes())?;
            if self.peek() == b',' {
                self.pos += 1;
            }
        }
        self.close();
        Ok(())
    }
}

fn unquote(quoted: &[u8]) -> String {
    let text = &quoted[1..quoted.len() - 1];
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(escape) = rest.iter().position(|c| *c == b'\\') {
        out.push_str(&decode_utf8(&rest[..escape]));
        rest = &rest[escape + 1..];
        let c = rest[0];
        if c == b'u' {
            let (decoded, length) = unicode_escape(rest);
            out.push(decoded);
            rest = &rest[length..];
            continue;
        }
        out.push(match c {
            b'b' => '\x08',
            b'f' => '\x0c',
            b'n' => '\n',
            b'r' => '\r',
            b't' => '\t',
            other => other as char,
        });
        rest = &rest[1..];
    }
    out.push_str(&decode_utf8(rest));
    out
}

/// Decodes `uXXXX`, joining a surrogate pair. A lone surrogate becomes U+FFFD.
fn unicode_escape(text: &[u8]) -> (char, usize) {
    let unit = |digits: &[u8]| {
        std::str::from_utf8(digits)
            .ok()
            .and_then(|s| u32::from_str_radix(s, 16).ok())
            .unwrap_or(0xfffd)
    };
    let first = unit(&text[1..5]);
    if (0xd800..0xdc00).contains(&first) && text.len() >= 11 && &text[5..7] == b"\\u" {
        let second = unit(&text[7..11]);
        if (0xdc00..0xe000).contains(&second) {
            let code = 0x10000 + ((first - 0xd800) << 10) + (second - 0xdc00);
            return (char::from_u32(code).unwrap_or('\u{fffd}'), 11);
        }
    }
    (char::from_u32(first).unwrap_or('\u{fffd}'), 5)
}
