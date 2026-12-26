use rand::RngExt;
use uuid::Uuid;

use super::ERR_INVALID_MAX;
use crate::gocompat::base64::Encoding;
use crate::gocompat::error::Result;

/// 22 characters of URL-safe base64 that do not start with `-` or `_`.
pub fn gen_random_string() -> String {
    loop {
        let text = Encoding::RawUrl.encode(Uuid::new_v4().as_bytes());
        if !text.starts_with(['-', '_']) {
            return text;
        }
    }
}

/// A uniform random number in `0..the_max`.
pub fn gen_random_int64(the_max: i64) -> Result<i64> {
    if the_max <= 0 {
        return Err(ERR_INVALID_MAX);
    }
    // A cryptographically secure generator that the operating system seeds.
    Ok(rand::rng().random_range(0..the_max))
}
