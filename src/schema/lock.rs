use std::time::Instant;

use super::{RDB_PREFIX_LOCK, REDIS_TIMEOUT_MILLI_TS, rdb};
use crate::db::{ERR_DEADLINE_EXCEEDED, rdb_del_if_equal, rdb_set_nx};
use crate::gocompat::Duration;
use crate::gocompat::error::Result;
use crate::types::now_nano_ts;

/// The returned token identifies the holder and must be passed to [`unlock`].
///
/// Err: `db::ERR_RDB_ALREADY_EXISTS` if someone else holds the lock.
pub async fn try_lock(key: &str, expire_ts_duration: Duration) -> Result<String> {
    let start = Instant::now();
    let token = now_nano_ts().0.to_string();
    let key = format!("{RDB_PREFIX_LOCK}{key}");
    rdb_set_nx(rdb(), &key, &token, expire_ts_duration).await?;

    // `db` has a timeout of its own, which can be longer. The lock is not given back here either
    // when it was taken too late; it expires.
    let timeout = Duration(REDIS_TIMEOUT_MILLI_TS.get().0.wrapping_mul(1_000_000));
    if start.elapsed() >= timeout.to_std() {
        return Err(ERR_DEADLINE_EXCEEDED);
    }
    Ok(token)
}

/// Releases the lock only if it is still held with the given token.
///
/// The lock may have expired and been re-acquired by someone else; deleting it
/// unconditionally would release that holder's lock.
pub async fn unlock(key: &str, token: &str) -> Result<()> {
    rdb_del_if_equal(rdb(), &format!("{RDB_PREFIX_LOCK}{key}"), token).await
}
