use std::collections::BTreeMap;

use mongodb::bson::{Bson, RawDocumentBuf};

use crate::gocompat::GoValue;
use crate::gocompat::bson::{self, DecodeError, RawValue};
use crate::gocompat::error::{Error, Result};
use crate::gocompat::json::decode::{DecodeResult, Decoder, Fail};

/// A Go `bson.M` or `map[string]any`, for filters and updates. Build it with
/// [`bson_m!`](crate::bson_m).
///
/// The values are encoded when they are added. An error is reported by the operation that the map
/// is given to, as in Go.
#[derive(Debug, Clone, Default)]
pub struct M(BTreeMap<String, Result<Encoded>>);

#[derive(Debug, Clone)]
struct Encoded {
    element_type: u8,
    data: Vec<u8>,
}

/// `bson.M{key: value, ...}`. The values may have different types:
///
/// ```ignore
/// let query = bson_m! { USER_USER_ID_B => user_id, "$set" => update };
/// ```
#[macro_export]
macro_rules! bson_m {
    ($($key:expr => $value:expr),* $(,)?) => {
        $crate::db::M::default()$(.with($key, &$value))*
    };
}

impl M {
    pub fn set(&mut self, key: &str, value: &dyn GoValue) {
        let mut data = Vec::new();
        let encoded = value
            .bson_encode(&mut data)
            .map(|element_type| Encoded { element_type, data });
        self.0.insert(key.to_string(), encoded);
    }

    pub fn with(mut self, key: &str, value: &dyn GoValue) -> Self {
        self.set(key, value);
        self
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

const ONLY_WRITTEN: &str = "a filter or an update can only be written to MongoDB";

impl GoValue for M {
    fn go_type(&self) -> String {
        "primitive.M".to_string()
    }

    /// The map is never nil.
    fn is_zero(&self) -> bool {
        false
    }

    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn json_encode(&self, _out: &mut Vec<u8>) -> Result<()> {
        Err(Error::new(ONLY_WRITTEN))
    }

    fn json_decode(&mut self, decoder: &mut Decoder<'_>) -> DecodeResult {
        Err(Fail::Mismatch(decoder.describe()))
    }

    fn bson_encode(&self, out: &mut Vec<u8>) -> Result<u8> {
        bson::write_document(out, |out| {
            for (key, value) in &self.0 {
                let value = value.as_ref().map_err(Clone::clone)?;
                bson::write_element_with(out, key.as_bytes(), |out| {
                    out.extend_from_slice(&value.data);
                    Ok(value.element_type)
                })?;
            }
            Ok(())
        })?;
        Ok(bson::EMBEDDED_DOCUMENT)
    }

    fn bson_decode(&mut self, _value: RawValue<'_>) -> std::result::Result<(), DecodeError> {
        Err(DecodeError::new(ONLY_WRITTEN))
    }

    fn go_string(&self) -> String {
        format!("{:?}", self.0.keys())
    }
}

/// One entry of a bulk write. As with [`M`], an error in it is reported by the operation.
#[derive(Debug, Clone)]
pub struct UpdatePair {
    pub(super) filter: Result<RawDocumentBuf>,
    pub(super) update: Result<RawDocumentBuf>,
}

impl UpdatePair {
    pub fn new(filter: &dyn GoValue, update: &dyn GoValue) -> Self {
        UpdatePair {
            filter: bson::to_raw_document(filter),
            update: bson::to_raw_document(update),
        }
    }
}

/// `mongo.UpdateResult`
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UpdateResult {
    /// Documents that existed. An upserted one is not counted.
    pub matched_count: i64,
    pub modified_count: i64,
    pub upserted_count: i64,
    pub upserted_id: Option<Bson>,
}

/// `mongo.BulkWriteResult`, without the counts of inserts and deletes, which are not used.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BulkWriteResult {
    /// Documents that existed. An upserted one is not counted.
    pub matched_count: i64,
    pub modified_count: i64,
    pub upserted_count: i64,
    /// The `_id` of the created document by the index of its [`UpdatePair`].
    pub upserted_ids: BTreeMap<i64, Bson>,
}
