//! Slices, maps and pointers. Slices and maps know whether they are nil, because Go writes nil
//! as `null` and an empty one as `[]` or `{}`.

use std::collections::BTreeMap;
use std::fmt;
use std::ops::{Deref, DerefMut};

use super::base64::Encoding;
use super::bson::{self, DecodeError, RawValue};
use super::json::decode::{DecodeResult, Decoder, Fail, JsonError};
use super::json::encode::write_string;
use super::{GoStruct, GoValue, error};

/// A Go slice other than `[]byte`. `Default` is nil; collecting an iterator gives a non-nil one.
///
/// Go code that appends to `var s []T` keeps nil when nothing is appended. Port that with
/// `Slice::default()` and [`Slice::push`].
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Slice<T>(Option<Vec<T>>);

impl<T> Slice<T> {
    pub const fn nil() -> Self {
        Slice(None)
    }

    pub fn is_nil(&self) -> bool {
        self.0.is_none()
    }

    pub fn push(&mut self, value: T) {
        self.0.get_or_insert_default().push(value);
    }

    pub fn into_vec(self) -> Vec<T> {
        self.0.unwrap_or_default()
    }
}

impl<T> Default for Slice<T> {
    fn default() -> Self {
        Slice(None)
    }
}

impl<T: fmt::Debug> fmt::Debug for Slice<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            None => f.write_str("nil"),
            Some(items) => items.fmt(f),
        }
    }
}

impl<T> Deref for Slice<T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        self.0.as_deref().unwrap_or_default()
    }
}

impl<T> DerefMut for Slice<T> {
    fn deref_mut(&mut self) -> &mut [T] {
        self.0.as_deref_mut().unwrap_or_default()
    }
}

impl<T> From<Vec<T>> for Slice<T> {
    fn from(items: Vec<T>) -> Self {
        Slice(Some(items))
    }
}

impl<T> FromIterator<T> for Slice<T> {
    fn from_iter<I: IntoIterator<Item = T>>(items: I) -> Self {
        Slice(Some(items.into_iter().collect()))
    }
}

impl<T> Extend<T> for Slice<T> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, items: I) {
        for item in items {
            self.push(item);
        }
    }
}

impl<T> IntoIterator for Slice<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        self.into_vec().into_iter()
    }
}

impl<'a, T> IntoIterator for &'a Slice<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<T: GoValue + Default> GoValue for Slice<T> {
    fn go_type(&self) -> String {
        format!("[]{}", T::default().go_type())
    }

    fn is_zero(&self) -> bool {
        self.is_nil()
    }

    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn json_encode(&self, out: &mut Vec<u8>) -> error::Result<()> {
        let Some(items) = &self.0 else {
            out.extend_from_slice(b"null");
            return Ok(());
        };
        out.push(b'[');
        for (i, item) in items.iter().enumerate() {
            if i > 0 {
                out.push(b',');
            }
            item.json_encode(out)?;
        }
        out.push(b']');
        Ok(())
    }

    fn json_decode(&mut self, decoder: &mut Decoder<'_>) -> DecodeResult {
        if decoder.take_null() {
            self.0 = None;
            return Ok(());
        }
        if decoder.peek() != b'[' {
            return Err(Fail::Mismatch(decoder.describe()));
        }
        // A repeated key decodes into the existing elements, as in Go.
        let items = self.0.get_or_insert_default();
        let mut length = 0;
        decoder.array(|decoder| {
            if length == items.len() {
                items.push(T::default());
            }
            decoder.value(&mut items[length])?;
            length += 1;
            Ok(())
        })?;
        items.truncate(length);
        Ok(())
    }

    fn bson_encode(&self, out: &mut Vec<u8>) -> error::Result<u8> {
        let Some(items) = &self.0 else {
            return Ok(bson::NULL);
        };
        bson::write_document(out, |out| {
            for (i, item) in items.iter().enumerate() {
                bson::write_element(out, i.to_string().as_bytes(), item)?;
            }
            Ok(())
        })?;
        Ok(bson::ARRAY)
    }

    fn bson_decode(&mut self, value: RawValue<'_>) -> Result<(), DecodeError> {
        match value.element_type {
            bson::NULL | bson::UNDEFINED => {
                self.0 = None;
                return Ok(());
            }
            bson::ARRAY => {}
            bson::EMBEDDED_DOCUMENT => {
                return Err(DecodeError::new(format!(
                    "cannot decode document into {}",
                    self.go_type()
                )));
            }
            bson::BINARY => {
                return Err(DecodeError::new(
                    "SliceDecodeValue can only decode a binary into a byte array, got binary",
                ));
            }
            bson::STRING => {
                return Err(DecodeError::new(format!(
                    "SliceDecodeValue can only decode a string into a byte array, got {}",
                    T::default().go_type()
                )));
            }
            other => {
                return Err(DecodeError::new(format!(
                    "cannot decode {} into a slice",
                    bson::type_name(other)
                )));
            }
        }
        let mut items = Vec::new();
        for element in bson::elements(value.data)? {
            let (_, raw) = element?;
            let mut item = T::default();
            item.bson_decode(raw)
                .map_err(|e| e.in_key(&items.len().to_string()))?;
            items.push(item);
        }
        self.0 = Some(items);
        Ok(())
    }

    fn form_set_all(&mut self, values: &[String]) -> Option<Result<(), String>> {
        let items: Result<Vec<T>, String> = values
            .iter()
            .map(|value| {
                let mut item = T::default();
                item.form_set(value).map(|()| item)
            })
            .collect();
        Some(items.map(|items| self.0 = Some(items)))
    }

    fn go_string(&self) -> String {
        let items: Vec<String> = self.iter().map(GoValue::go_string).collect();
        format!("[{}]", items.join(" "))
    }

    fn query_items(&self) -> Option<Vec<String>> {
        Some(self.iter().map(GoValue::go_string).collect())
    }
}

/// A Go `[]byte`. `Default` is nil.
#[derive(Clone, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Bytes(Option<Vec<u8>>);

impl Bytes {
    pub const fn nil() -> Self {
        Bytes(None)
    }

    pub fn is_nil(&self) -> bool {
        self.0.is_none()
    }

    pub fn push(&mut self, value: u8) {
        self.0.get_or_insert_default().push(value);
    }

    pub fn extend_from_slice(&mut self, data: &[u8]) {
        if !data.is_empty() {
            self.0.get_or_insert_default().extend_from_slice(data);
        }
    }

    pub fn into_vec(self) -> Vec<u8> {
        self.0.unwrap_or_default()
    }
}

impl fmt::Debug for Bytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            None => f.write_str("nil"),
            Some(data) => write!(f, "b\"{}\"", data.escape_ascii()),
        }
    }
}

impl Deref for Bytes {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        self.0.as_deref().unwrap_or_default()
    }
}

impl From<Option<Vec<u8>>> for Bytes {
    fn from(data: Option<Vec<u8>>) -> Self {
        Bytes(data)
    }
}

impl From<Vec<u8>> for Bytes {
    fn from(data: Vec<u8>) -> Self {
        Bytes(Some(data))
    }
}

impl From<&[u8]> for Bytes {
    fn from(data: &[u8]) -> Self {
        Bytes(Some(data.to_vec()))
    }
}

impl<const N: usize> From<&[u8; N]> for Bytes {
    fn from(data: &[u8; N]) -> Self {
        Bytes(Some(data.to_vec()))
    }
}

impl From<&str> for Bytes {
    fn from(text: &str) -> Self {
        Bytes(Some(text.as_bytes().to_vec()))
    }
}

impl GoValue for Bytes {
    fn go_type(&self) -> String {
        "[]uint8".to_string()
    }

    fn is_zero(&self) -> bool {
        self.is_nil()
    }

    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn json_encode(&self, out: &mut Vec<u8>) -> error::Result<()> {
        match &self.0 {
            None => out.extend_from_slice(b"null"),
            Some(data) => write_string(out, Encoding::Std.encode(data).as_bytes()),
        }
        Ok(())
    }

    fn json_decode(&mut self, decoder: &mut Decoder<'_>) -> DecodeResult {
        match decoder.peek() {
            b'n' => {
                decoder.take_null();
                self.0 = None;
                Ok(())
            }
            b'"' => {
                match Encoding::Std.decode(decoder.string().as_bytes()) {
                    Ok(data) => self.0 = Some(data),
                    Err(error) => decoder.save_error(JsonError::Other(error.to_string())),
                }
                Ok(())
            }
            b'[' => {
                let mut items = Slice::<u8>::default();
                items.json_decode(decoder)?;
                self.0 = Some(items.into_vec());
                Ok(())
            }
            _ => Err(Fail::Mismatch(decoder.describe())),
        }
    }

    fn bson_encode(&self, out: &mut Vec<u8>) -> error::Result<u8> {
        Ok(match &self.0 {
            None => bson::NULL,
            Some(data) => {
                bson::write_binary(out, data);
                bson::BINARY
            }
        })
    }

    fn bson_decode(&mut self, value: RawValue<'_>) -> Result<(), DecodeError> {
        self.0 = bson::decode_bytes(value)?;
        Ok(())
    }

    fn form_set_all(&mut self, values: &[String]) -> Option<Result<(), String>> {
        let mut items = Slice::<u8>::default();
        let result = items.form_set_all(values);
        if matches!(result, Some(Ok(()))) {
            self.0 = Some(items.into_vec());
        }
        result
    }

    fn go_string(&self) -> String {
        let items: Vec<String> = self.iter().map(u8::to_string).collect();
        format!("[{}]", items.join(" "))
    }

    fn query_items(&self) -> Option<Vec<String>> {
        Some(self.iter().map(u8::to_string).collect())
    }
}

/// A type that can be a map key in JSON and BSON.
pub trait MapKey: Sized {
    fn to_key(&self) -> String;
    fn from_key(key: &str) -> Option<Self>;
}

impl MapKey for String {
    fn to_key(&self) -> String {
        self.clone()
    }

    fn from_key(key: &str) -> Option<Self> {
        Some(key.to_string())
    }
}

/// A Go map. `Default` is nil. JSON output is sorted by key, as in Go.
#[derive(Clone, PartialEq, Eq)]
pub struct Map<K, V>(Option<BTreeMap<K, V>>);

impl<K: Ord, V> Map<K, V> {
    pub fn is_nil(&self) -> bool {
        self.0.is_none()
    }

    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        self.0.get_or_insert_default().insert(key, value)
    }

    pub fn get(&self, key: &K) -> Option<&V> {
        self.0.as_ref()?.get(key)
    }

    pub fn len(&self) -> usize {
        self.0.as_ref().map_or(0, BTreeMap::len)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.0.iter().flatten()
    }
}

impl<K, V> Default for Map<K, V> {
    fn default() -> Self {
        Map(None)
    }
}

impl<K: fmt::Debug, V: fmt::Debug> fmt::Debug for Map<K, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            None => f.write_str("nil"),
            Some(entries) => entries.fmt(f),
        }
    }
}

impl<K: Ord, V> FromIterator<(K, V)> for Map<K, V> {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(entries: I) -> Self {
        Map(Some(entries.into_iter().collect()))
    }
}

impl<K, V> GoValue for Map<K, V>
where
    K: MapKey + GoValue + Default + Ord,
    V: GoValue + Default,
{
    fn go_type(&self) -> String {
        format!("map[{}]{}", K::default().go_type(), V::default().go_type())
    }

    fn is_zero(&self) -> bool {
        self.is_nil()
    }

    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn json_encode(&self, out: &mut Vec<u8>) -> error::Result<()> {
        if self.is_nil() {
            out.extend_from_slice(b"null");
            return Ok(());
        }
        // Integer keys sort as strings, so the map's own order is not enough.
        let mut entries: Vec<(String, &V)> = self.iter().map(|(k, v)| (k.to_key(), v)).collect();
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        out.push(b'{');
        for (i, (key, value)) in entries.into_iter().enumerate() {
            if i > 0 {
                out.push(b',');
            }
            write_string(out, key.as_bytes());
            out.push(b':');
            value.json_encode(out)?;
        }
        out.push(b'}');
        Ok(())
    }

    fn json_decode(&mut self, decoder: &mut Decoder<'_>) -> DecodeResult {
        if decoder.take_null() {
            self.0 = None;
            return Ok(());
        }
        if decoder.peek() != b'{' {
            return Err(Fail::Mismatch(decoder.describe()));
        }
        let entries = self.0.get_or_insert_default();
        decoder.object(|decoder, key| {
            let mut value = V::default();
            decoder.value(&mut value)?;
            let key = String::from_utf8_lossy(key);
            match K::from_key(&key) {
                Some(key) => {
                    entries.insert(key, value);
                }
                None => decoder.save_error(JsonError::Type {
                    value: format!("number {key}"),
                    go_type: K::default().go_type(),
                    struct_name: String::new(),
                    field: String::new(),
                }),
            }
            Ok(())
        })
    }

    fn bson_encode(&self, out: &mut Vec<u8>) -> error::Result<u8> {
        let Some(entries) = &self.0 else {
            return Ok(bson::NULL);
        };
        bson::write_document(out, |out| {
            for (key, value) in entries {
                bson::write_element(out, key.to_key().as_bytes(), value)?;
            }
            Ok(())
        })?;
        Ok(bson::EMBEDDED_DOCUMENT)
    }

    fn bson_decode(&mut self, value: RawValue<'_>) -> Result<(), DecodeError> {
        if value.is_null() {
            self.0 = None;
            return Ok(());
        }
        if value.element_type != bson::EMBEDDED_DOCUMENT {
            return Err(DecodeError::new(format!(
                "cannot decode {} into a {}",
                bson::type_name(value.element_type),
                self.go_type()
            )));
        }
        let entries = self.0.get_or_insert_default();
        for element in bson::elements(value.data)? {
            let (key, raw) = element?;
            let parsed = K::from_key(&key)
                .ok_or_else(|| DecodeError::new(format!("failed to unmarshal number key {key}")))?;
            let mut item = V::default();
            item.bson_decode(raw).map_err(|e| e.in_key(&key))?;
            entries.insert(parsed, item);
        }
        Ok(())
    }

    fn form_set(&mut self, value: &str) -> Result<(), String> {
        super::json::from_slice(value.trim().as_bytes(), self).map_err(|e| e.to_string())
    }

    fn go_string(&self) -> String {
        let entries: Vec<String> = self
            .iter()
            .map(|(k, v)| format!("{}:{}", k.go_string(), v.go_string()))
            .collect();
        format!("map[{}]", entries.join(" "))
    }
}

/// A Go pointer.
impl<T: GoValue + Default> GoValue for Option<T> {
    fn go_type(&self) -> String {
        format!("*{}", T::default().go_type())
    }

    fn is_zero(&self) -> bool {
        self.is_none()
    }

    fn reports_zero(&self) -> bool {
        self.as_ref().is_some_and(GoValue::reports_zero)
    }

    fn json_encode(&self, out: &mut Vec<u8>) -> error::Result<()> {
        match self {
            None => {
                out.extend_from_slice(b"null");
                Ok(())
            }
            Some(value) => value.json_encode(out),
        }
    }

    fn json_decode(&mut self, decoder: &mut Decoder<'_>) -> DecodeResult {
        if decoder.take_null() {
            *self = None;
            return Ok(());
        }
        // Go through the decoder so that a mismatch names the pointed-to type.
        decoder.value(self.get_or_insert_default())
    }

    fn bson_encode(&self, out: &mut Vec<u8>) -> error::Result<u8> {
        match self {
            None => Ok(bson::NULL),
            Some(value) => value.bson_encode(out),
        }
    }

    fn bson_decode(&mut self, value: RawValue<'_>) -> Result<(), DecodeError> {
        if value.is_null() {
            *self = None;
            return Ok(());
        }
        self.get_or_insert_default().bson_decode(value)
    }

    fn form_set(&mut self, value: &str) -> Result<(), String> {
        let mut parsed = T::default();
        parsed.form_set(value)?;
        *self = Some(parsed);
        Ok(())
    }

    fn form_set_all(&mut self, values: &[String]) -> Option<Result<(), String>> {
        let mut value = self.take().unwrap_or_default();
        let result = value.form_set_all(values);
        if matches!(result, Some(Ok(()))) {
            *self = Some(value);
        }
        result
    }

    fn go_string(&self) -> String {
        self.as_ref().map_or_else(String::new, GoValue::go_string)
    }

    fn query_items(&self) -> Option<Vec<String>> {
        self.as_ref()?.query_items()
    }

    fn as_struct(&self) -> Option<&dyn GoStruct> {
        self.as_ref()?.as_struct()
    }

    fn with_struct_mut(
        &mut self,
        visit: &mut dyn FnMut(&mut dyn GoStruct) -> Result<bool, String>,
    ) -> Option<Result<bool, String>> {
        if let Some(value) = self {
            return value.with_struct_mut(visit);
        }
        let mut value = T::default();
        let result = value.with_struct_mut(visit);
        if matches!(result, Some(Ok(true))) {
            *self = Some(value);
        }
        result
    }
}

/// Only here so that recursive types can be boxed; it is invisible in Go terms.
impl<T: GoValue + Default> GoValue for Box<T> {
    fn go_type(&self) -> String {
        (**self).go_type()
    }

    fn is_zero(&self) -> bool {
        (**self).is_zero()
    }

    fn is_empty(&self) -> bool {
        (**self).is_empty()
    }

    fn json_encode(&self, out: &mut Vec<u8>) -> error::Result<()> {
        (**self).json_encode(out)
    }

    fn json_decode(&mut self, decoder: &mut Decoder<'_>) -> DecodeResult {
        (**self).json_decode(decoder)
    }

    fn bson_encode(&self, out: &mut Vec<u8>) -> error::Result<u8> {
        (**self).bson_encode(out)
    }

    fn bson_decode(&mut self, value: RawValue<'_>) -> Result<(), DecodeError> {
        (**self).bson_decode(value)
    }

    fn form_set(&mut self, value: &str) -> Result<(), String> {
        (**self).form_set(value)
    }

    fn form_set_all(&mut self, values: &[String]) -> Option<Result<(), String>> {
        (**self).form_set_all(values)
    }

    fn go_string(&self) -> String {
        (**self).go_string()
    }

    fn query_items(&self) -> Option<Vec<String>> {
        (**self).query_items()
    }

    fn as_struct(&self) -> Option<&dyn GoStruct> {
        (**self).as_struct()
    }

    fn with_struct_mut(
        &mut self,
        visit: &mut dyn FnMut(&mut dyn GoStruct) -> Result<bool, String>,
    ) -> Option<Result<bool, String>> {
        (**self).with_struct_mut(visit)
    }
}
