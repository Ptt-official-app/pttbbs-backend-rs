use super::init::rdb;
use crate::db::{rdb_get_without_timeout, rdb_set_without_timeout};
use crate::gocompat::Duration;
use crate::gocompat::error::Result;
use crate::gocompat::strconv::parse_int;

pub const REDIS_USER_VISIT_COUNT: &str = "user_visit_count";
pub const REDIS_USER_VISIT_COUNT_EXP: Duration = Duration::from_secs(10 * 60);

/// try to set user visit count to redis
pub async fn set_user_visit_count(count: i64) -> Result<()> {
    rdb_set_without_timeout(
        rdb(),
        REDIS_USER_VISIT_COUNT,
        &count.to_string(),
        REDIS_USER_VISIT_COUNT_EXP,
    )
    .await
}

/// 0 when the count is unknown.
pub async fn get_user_visit_count() -> i64 {
    match rdb_get_without_timeout(rdb(), REDIS_USER_VISIT_COUNT).await {
        Ok(count) => parse_int(&count, 10, 64).unwrap_or(0),
        Err(_) => 0,
    }
}
