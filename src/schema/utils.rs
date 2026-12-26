use super::ERR_NOT_FOUND;
use crate::bson_m;
use crate::db::{Collection, ERR_NO_DOCUMENTS, M, UpdatePair};
use crate::gocompat::error::{Error, Result};
use crate::gocompat::{Duration, GoValue, Slice, json};
use crate::types::NanoTS;

pub fn get_block(the_len: isize, max_block: isize) -> isize {
    the_len.min(max_block)
}

/// The value of a Redis key.
pub(super) fn to_json_text(value: &dyn GoValue) -> Result<String> {
    String::from_utf8(json::to_vec(value)?).map_err(Error::from_display)
}

/// Reads a value written by [`to_json_text`]. JSON `null` leaves the default.
pub(super) fn from_json_text<T: GoValue + Default>(text: &str) -> Result<T> {
    let mut value = T::default();
    json::from_slice(text.as_bytes(), &mut value).map_err(Error::from_display)?;
    Ok(value)
}

/// Turns the error of a database that means "no such entry" into `ERR_NOT_FOUND`.
pub(super) fn not_found_if(missing: Error) -> impl FnOnce(Error) -> Error {
    move |error| {
        if error == missing {
            ERR_NOT_FOUND
        } else {
            error
        }
    }
}

pub(super) fn one_second_longer(duration: Duration) -> Duration {
    Duration(duration.0.wrapping_add(Duration::SECOND.0))
}

/// Go returns nil without an error when there is no such document.
pub(super) fn none_if_no_documents<T>(found: Result<T>) -> Result<Option<T>> {
    match found {
        Err(e) if e == ERR_NO_DOCUMENTS => Ok(None),
        found => found.map(Some),
    }
}

/// The condition that a document does not have the field.
pub(super) fn not_exists() -> M {
    bson_m! { "$exists" => false }
}

/// The documents of `filter` whose time in `field` is missing or before `update_nano_ts`, so that an
/// old update never replaces a newer one.
pub(super) fn updated_before(filter: &M, field: &str, update_nano_ts: NanoTS) -> M {
    let never = filter.clone().with(field, &not_exists());
    let before = bson_m! { "$lt" => update_nano_ts };
    let earlier = filter.clone().with(field, &before);
    bson_m! { "$or" => Slice::from(vec![never, earlier]) }
}

/// Creates the items that do not exist yet, and returns the others.
pub(super) async fn create_missing<'a, T: GoValue, Q: GoValue>(
    collection: &Collection,
    items: &'a [T],
    query: impl Fn(&T) -> Q,
) -> Result<Vec<&'a T>> {
    let pairs: Vec<UpdatePair> = items
        .iter()
        .map(|item| UpdatePair::new(&query(item), item))
        .collect();
    let r = collection.bulk_create_only(&pairs).await?;
    Ok((0..)
        .zip(items)
        .filter(|(idx, _)| !r.upserted_ids.contains_key(idx))
        .map(|(_, item)| item)
        .collect())
}

/// Stores the fields of `document` and removes the fields in `removed`.
pub(super) fn set_and_unset<T: GoValue>(document: &T, removed: &[&str]) -> M {
    let mut unset = M::default();
    for field in removed {
        unset.set(field, &true);
    }
    bson_m! { "$set" => *document, "$unset" => unset }
}
