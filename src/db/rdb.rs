use redis::{Cmd, RedisError, Script, cmd};

use super::deadline::with_timeout;
use super::{ERR_RDB_ALREADY_EXISTS, ERR_REDIS_NIL, REDIS_TIMEOUT_MILLI_TS, RedisClient};
use crate::gocompat::Duration;
use crate::gocompat::error::{Error, Result};
use crate::gocompat::gostring::decode_utf8;

/// `redis.KeepTTL`
const KEEP_TTL: Duration = Duration(-1);
const MILLISECOND: Duration = Duration(1_000_000);

macro_rules! with_redis_timeout {
    ($($body:tt)*) => {
        with_timeout(REDIS_TIMEOUT_MILLI_TS.get(), async { $($body)* }).await
    };
}

/// Err: `ERR_REDIS_NIL` if the key does not exist.
pub async fn rdb_get(rdb: &RedisClient, key: &str) -> Result<String> {
    with_timeout(
        REDIS_TIMEOUT_MILLI_TS.get(),
        rdb_get_without_timeout(rdb, key),
    )
    .await
}

/// Only for the places where the Go version uses the client itself instead of its package `db`.
/// `REDIS_TIMEOUT_MILLI_TS` does not apply; a command may take many seconds until it fails.
///
/// Err: `ERR_REDIS_NIL` if the key does not exist.
pub async fn rdb_get_without_timeout(rdb: &RedisClient, key: &str) -> Result<String> {
    let value: Option<Vec<u8>> = query(rdb, cmd("get").arg(key)).await?;
    value.as_deref().map(decode_utf8).ok_or(ERR_REDIS_NIL)
}

/// Err: `ERR_RDB_ALREADY_EXISTS` if the set has the value. The key gets the new TTL anyway.
pub async fn rdb_sadd(
    rdb: &RedisClient,
    key: &str,
    value: &str,
    expire_ts_duration: Duration,
) -> Result<()> {
    with_redis_timeout! {
        let added: i64 = query(rdb, cmd("sadd").arg(key).arg(value)).await?;
        if expire_ts_duration.0 > 0 {
            let seconds = whole_units(expire_ts_duration, Duration::SECOND);
            let _: i64 = query(rdb, cmd("expire").arg(key).arg(seconds)).await?;
        }
        if added == 0 {
            return Err(ERR_RDB_ALREADY_EXISTS);
        }
        Ok(())
    }
}

pub async fn rdb_smembers(rdb: &RedisClient, key: &str) -> Result<Vec<String>> {
    with_redis_timeout! {
        let values: Vec<Vec<u8>> = query(rdb, cmd("smembers").arg(key)).await?;
        Ok(values.iter().map(|value| decode_utf8(value)).collect())
    }
}

pub async fn rdb_srem(rdb: &RedisClient, key: &str, value: &str) -> Result<()> {
    with_redis_timeout! {
        let _: i64 = query(rdb, cmd("srem").arg(key).arg(value)).await?;
        Ok(())
    }
}

/// A zero duration keeps the TTL that the key has.
pub async fn rdb_set(
    rdb: &RedisClient,
    key: &str,
    value: &str,
    expire_ts_duration: Duration,
) -> Result<()> {
    let expire_ts_duration = match expire_ts_duration {
        Duration(0) => KEEP_TTL,
        duration => duration,
    };
    with_timeout(
        REDIS_TIMEOUT_MILLI_TS.get(),
        rdb_set_without_timeout(rdb, key, value, expire_ts_duration),
    )
    .await
}

/// Only for the places where the Go version uses the client itself instead of its package `db`,
/// like `rdb_get_without_timeout`. A zero duration means no TTL.
pub async fn rdb_set_without_timeout(
    rdb: &RedisClient,
    key: &str,
    value: &str,
    expire_ts_duration: Duration,
) -> Result<()> {
    let mut command = cmd("set");
    command.arg(key).arg(value);
    if expire_ts_duration.0 > 0 {
        add_expiry(&mut command, expire_ts_duration);
    } else if expire_ts_duration == KEEP_TTL {
        command.arg("keepttl");
    }
    query(rdb, &command).await
}

/// Err: `ERR_RDB_ALREADY_EXISTS` if the key exists. A zero duration means no TTL.
pub async fn rdb_set_nx(
    rdb: &RedisClient,
    key: &str,
    value: &str,
    expire_ts_duration: Duration,
) -> Result<()> {
    with_redis_timeout! {
        let mut command = cmd("set");
        command.arg(key).arg(value);
        if expire_ts_duration.0 == 0 || expire_ts_duration == KEEP_TTL {
            command.arg("keepttl");
        } else {
            add_expiry(&mut command, expire_ts_duration);
        }
        let is_set: Option<String> = query(rdb, command.arg("nx")).await?;
        is_set.map(|_| ()).ok_or(ERR_RDB_ALREADY_EXISTS)
    }
}

pub async fn rdb_del(rdb: &RedisClient, key: &str) -> Result<()> {
    rdb_del_existing(rdb, key).await?;
    Ok(())
}

pub(super) const RDB_DEL_IF_EQUAL_SCRIPT: &str = r#"
if redis.call("GET", KEYS[1]) == ARGV[1] then
	return redis.call("DEL", KEYS[1])
end
return 0
"#;

/// Deletes key only if its current value equals value (compare-and-delete).
pub async fn rdb_del_if_equal(rdb: &RedisClient, key: &str, value: &str) -> Result<()> {
    with_redis_timeout! {
        run_script(rdb, RDB_DEL_IF_EQUAL_SCRIPT, key, value).await?;
        Ok(())
    }
}

/// Deletes the key and reports whether this call was the one that removed it.
/// Redis executes DEL atomically, so concurrent callers see true exactly once.
pub async fn rdb_del_existing(rdb: &RedisClient, key: &str) -> Result<bool> {
    with_redis_timeout! {
        let deleted: i64 = query(rdb, cmd("del").arg(key)).await?;
        Ok(deleted == 1)
    }
}

// The TTL is set whenever the key has none, not only when the counter is created.
// A separate INCR then EXPIRE can be interrupted (timeout, crash) between the two
// calls and leave a counter without TTL, which would never expire.
// Keys that already have a TTL are not extended, so the window stays fixed.
pub(super) const RDB_INCR_WITH_EXPIRE_SCRIPT: &str = r#"
local value = redis.call('INCR', KEYS[1])
if tonumber(ARGV[1]) > 0 and redis.call('PTTL', KEYS[1]) < 0 then
	redis.call('PEXPIRE', KEYS[1], ARGV[1])
end
return value
"#;

/// Increments key and makes sure it has a TTL.
///
/// Subsequent increments do not extend the window.
pub async fn rdb_incr_with_expire(
    rdb: &RedisClient,
    key: &str,
    expire_ts_duration: Duration,
) -> Result<i64> {
    with_redis_timeout! {
        let milliseconds = (expire_ts_duration.0 / MILLISECOND.0).to_string();
        run_script(rdb, RDB_INCR_WITH_EXPIRE_SCRIPT, key, &milliseconds).await
    }
}

/// `redis.Script.Run`
async fn run_script(rdb: &RedisClient, code: &str, key: &str, argument: &str) -> Result<i64> {
    let command = |name: &str, script: &str| {
        let mut command = cmd(name);
        command.arg(script).arg(1).arg(key).arg(argument);
        command
    };
    let hash = command("evalsha", Script::new(code).get_hash());
    match rdb.query(&hash).await {
        Err(error) if error.code() == Some("NOSCRIPT") => query(rdb, &command("eval", code)).await,
        result => result.map_err(redis_error),
    }
}

async fn query<T: redis::FromRedisValue>(rdb: &RedisClient, command: &Cmd) -> Result<T> {
    rdb.query(command).await.map_err(redis_error)
}

/// The text of go-redis: an error of the server is passed on as it was received.
fn redis_error(error: RedisError) -> Error {
    match (error.code(), error.detail()) {
        (Some(code), Some(detail)) => Error::from_display(format!("{code} {detail}")),
        (Some(code), None) => Error::from_display(code),
        (None, _) => Error::from_display(error),
    }
}

fn add_expiry(command: &mut Cmd, duration: Duration) {
    if duration < Duration::SECOND || duration.0 % Duration::SECOND.0 != 0 {
        command.arg("px").arg(whole_units(duration, MILLISECOND));
    } else {
        command
            .arg("ex")
            .arg(whole_units(duration, Duration::SECOND));
    }
}

/// `formatMs` and `formatSec`: a positive duration below one unit is rounded up, because zero is
/// invalid as a TTL.
fn whole_units(duration: Duration, unit: Duration) -> i64 {
    if duration.0 > 0 && duration < unit {
        1
    } else {
        duration.0 / unit.0
    }
}
