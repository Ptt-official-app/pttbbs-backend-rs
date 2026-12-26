use std::sync::Arc;
use std::time::Duration;

use redis::io::tcp::TcpSettings;
use redis::{
    Cmd, ConnectionAddr, ErrorKind, FromRedisValue, IntoConnectionInfo, RedisConnectionInfo,
    RedisError, RedisResult,
};

use super::redis_pool::{Limits, Pool};

// The defaults of go-redis v8.
const MAX_RETRIES: u32 = 3;
const MIN_RETRY_BACKOFF: Duration = Duration::from_millis(8);
const MAX_RETRY_BACKOFF: Duration = Duration::from_millis(512);

/// `redis.Client`: connects when a command needs a connection. Clones share the pool.
#[derive(Clone)]
pub struct RedisClient {
    pool: RedisResult<Arc<Pool>>,
}

impl RedisClient {
    /// `redis.NewClient` without a password. It does not fail when Redis is down.
    pub fn new(host: &str, db: i64) -> Self {
        Self::with_limits(host, db, Limits::default())
    }

    pub(super) fn with_limits(host: &str, db: i64, limits: Limits) -> Self {
        RedisClient {
            pool: open(host, db).map(|client| Pool::new(client, limits)),
        }
    }

    /// Sends a command, and sends it again after the failures that go-redis retries.
    /// It always ends, because each step of an attempt has a limit, but that can take many seconds.
    pub(super) async fn query<T: FromRedisValue>(&self, command: &Cmd) -> RedisResult<T> {
        let pool = self.pool.as_ref().map_err(Clone::clone)?;
        let mut retries = 0;
        loop {
            let result = match pool.get().await {
                Ok(connection) => connection.query(command).await,
                Err(error) => Err(error),
            };
            match result {
                Err(error) if retries < MAX_RETRIES && is_retryable(&error) => {
                    retries += 1;
                    tokio::time::sleep(retry_backoff(retries)).await;
                }
                result => return result,
            }
        }
    }

    /// Removes every key, only in the DB of the test run.
    #[cfg(test)]
    pub async fn flush_db(&self) -> RedisResult<()> {
        let pool = self.pool.as_ref().map_err(Clone::clone)?;
        assert_eq!(
            pool.db(),
            crate::testutil::redis_db(),
            "refusing to flush a DB outside of the test run"
        );
        self.query(&redis::cmd("flushdb")).await
    }
}

fn open(host: &str, db: i64) -> RedisResult<redis::Client> {
    let (name, port) = host
        .rsplit_once(':')
        .and_then(|(name, port)| Some((name, port.parse().ok()?)))
        .ok_or((ErrorKind::InvalidClientConfig, "invalid Redis address"))?;
    let name = name.trim_start_matches('[').trim_end_matches(']');
    // `net.Dial` takes an address without a host for this machine.
    let name = if name.is_empty() { "localhost" } else { name };
    let info = ConnectionAddr::Tcp(name.to_string(), port)
        .into_connection_info()?
        .set_redis_settings(
            RedisConnectionInfo::default()
                .set_db(db)
                // Telling Redis the name of the library would cost each connection a round trip.
                .set_skip_set_lib_name(),
        )
        // Without it, the end of a long command may wait until the start of it is acknowledged.
        .set_tcp_settings(TcpSettings::default().set_nodelay(true));
    redis::Client::open(info)
}

/// `shouldRetry`
fn is_retryable(error: &RedisError) -> bool {
    match error.code() {
        None => error.is_io_error() || error.is_connection_dropped() || error.is_timeout(),
        Some("ERR") => error.detail() == Some("max number of clients reached"),
        Some(code) => matches!(code, "LOADING" | "READONLY" | "CLUSTERDOWN" | "TRYAGAIN"),
    }
}

/// `internal.RetryBackoff`
fn retry_backoff(retry: u32) -> Duration {
    let spread = MIN_RETRY_BACKOFF * (1 << retry);
    (MIN_RETRY_BACKOFF + spread.mul_f64(rand::random())).min(MAX_RETRY_BACKOFF)
}
