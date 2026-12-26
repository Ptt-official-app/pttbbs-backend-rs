//! `RefreshBrdnameWhiteListMap` and `RefreshBrdnameBlackListMap` of `board_utils.go`.

use std::fmt;
use std::marker::PhantomData;
use std::sync::Arc;

use serde::de::{Deserialize, Deserializer, Error as _, IgnoredAny, MapAccess, Visitor};

use super::{BRDNAME_BLACK_LIST_MAP, BRDNAME_WHITE_LIST_MAP};
use crate::configutil::Global;
use crate::gocompat::Map;
use crate::gocompat::error::{Error, Result, read_file};
use crate::types::{BRDNAME_BLACK_LIST_MAP_FILENAME, BRDNAME_WHITE_LIST_MAP_FILENAME};

pub fn refresh_brdname_white_list_map() -> Result<usize> {
    refresh(&BRDNAME_WHITE_LIST_MAP_FILENAME, &BRDNAME_WHITE_LIST_MAP)
}

pub fn refresh_brdname_black_list_map() -> Result<usize> {
    refresh(&BRDNAME_BLACK_LIST_MAP_FILENAME, &BRDNAME_BLACK_LIST_MAP)
}

/// Returns the number of boards in the file. The list stays as it is when the file is not valid.
fn refresh<T: ListValue>(
    filename: &Global<String>,
    list: &Global<Option<Arc<Map<String, T>>>>,
) -> Result<usize> {
    let filename = filename.get();
    if filename.is_empty() {
        return Ok(0);
    }
    let content = read_file(&filename)?;
    let new_list: Map<String, T> = parse(&content).map_err(Error::from_display)?;
    let n_boards = new_list.len();
    list.set(Some(Arc::new(new_list)));
    Ok(n_boards)
}

/// Go reads the first document and ignores the others.
fn parse<T: ListValue>(content: &[u8]) -> std::result::Result<Map<String, T>, yaml_serde::Error> {
    let Some(document) = yaml_serde::Deserializer::from_slice(content).next() else {
        return Ok(Map::default());
    };
    let list: Option<List<T>> = Option::deserialize(document)?;
    Ok(list.map(|list| list.0).unwrap_or_default())
}

/// The value of a plain scalar.
enum Scalar {
    Null,
    Bool(bool),
    Integer(i64),
    Float(f64),
    Text(String),
}

trait ListValue: Clone {
    /// None if yaml.v3 refuses it.
    fn from_scalar(scalar: &Scalar) -> Option<Self>;
}

impl ListValue for isize {
    fn from_scalar(scalar: &Scalar) -> Option<Self> {
        match scalar {
            Scalar::Null => Some(0),
            Scalar::Integer(value) => Some(*value as isize),
            Scalar::Float(value) if value.abs() <= i64::MAX as f64 => Some(*value as isize),
            _ => None,
        }
    }
}

impl ListValue for bool {
    fn from_scalar(scalar: &Scalar) -> Option<Self> {
        match scalar {
            Scalar::Null => Some(false),
            Scalar::Bool(value) => Some(*value),
            // yaml.v3 takes the words of YAML 1.1 where a bool is expected.
            Scalar::Text(text) => match text.as_str() {
                "y" | "Y" | "yes" | "Yes" | "YES" | "on" | "On" | "ON" => Some(true),
                "n" | "N" | "no" | "No" | "NO" | "off" | "Off" | "OFF" => Some(false),
                _ => None,
            },
            _ => None,
        }
    }
}

struct List<T>(Map<String, T>);

impl<'de, T: ListValue> Deserialize<'de> for List<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        deserializer.deserialize_map(ListVisitor(PhantomData))
    }
}

struct ListVisitor<T>(PhantomData<T>);

impl<'de, T: ListValue> Visitor<'de> for ListVisitor<T> {
    type Value = List<T>;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a map of board names")
    }

    fn visit_map<A: MapAccess<'de>>(
        self,
        mut entries: A,
    ) -> std::result::Result<List<T>, A::Error> {
        let mut list = Map::default();
        while let Some(brdname) = entries.next_key::<Option<String>>()? {
            let Some(brdname) = brdname else {
                entries.next_value::<IgnoredAny>()?;
                continue;
            };
            let value = T::from_scalar(&entries.next_value()?)
                .ok_or_else(|| A::Error::custom(format!("invalid value of {brdname}")))?;
            if list.get(&brdname).is_some() {
                return Err(A::Error::custom(format!("{brdname} is already defined")));
            }
            list.insert(brdname, value);
        }
        Ok(List(list))
    }
}

impl<'de> Deserialize<'de> for Scalar {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        deserializer.deserialize_any(ScalarVisitor)
    }
}

struct ScalarVisitor;

impl Visitor<'_> for ScalarVisitor {
    type Value = Scalar;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a scalar")
    }

    fn visit_unit<E>(self) -> std::result::Result<Scalar, E> {
        Ok(Scalar::Null)
    }

    fn visit_bool<E>(self, value: bool) -> std::result::Result<Scalar, E> {
        Ok(Scalar::Bool(value))
    }

    fn visit_i64<E>(self, value: i64) -> std::result::Result<Scalar, E> {
        Ok(Scalar::Integer(value))
    }

    fn visit_u64<E: serde::de::Error>(self, value: u64) -> std::result::Result<Scalar, E> {
        let value = i64::try_from(value).map_err(E::custom)?;
        Ok(Scalar::Integer(value))
    }

    fn visit_f64<E>(self, value: f64) -> std::result::Result<Scalar, E> {
        Ok(Scalar::Float(value))
    }

    fn visit_str<E>(self, value: &str) -> std::result::Result<Scalar, E> {
        Ok(Scalar::Text(value.to_string()))
    }
}
