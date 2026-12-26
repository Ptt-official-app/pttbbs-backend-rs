use super::{RDB_PREFIX_AUTH_RATE_LIMIT, rdb};
use crate::db::rdb_incr_with_expire;
use crate::gocompat::Duration;
use crate::gocompat::error::Result;

/// Counts a login / register request from client_ip and returns the number of requests in the
/// current fixed window.
pub async fn incr_auth_rate_limit(client_ip: &str, window_duration: Duration) -> Result<i64> {
    let key = format!("{RDB_PREFIX_AUTH_RATE_LIMIT}{client_ip}");
    rdb_incr_with_expire(rdb(), &key, window_duration).await
}
