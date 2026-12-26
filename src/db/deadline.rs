use std::future::Future;
use std::time::Instant;

use super::ERR_DEADLINE_EXCEEDED;
use crate::gocompat::Duration;
use crate::gocompat::error::Result;

/// The time that a timeout setting means.
pub(super) fn timeout_of(milliseconds: Duration) -> std::time::Duration {
    Duration(milliseconds.0.wrapping_mul(1_000_000)).to_std()
}

/// `context.WithTimeout` around one operation. An operation that ends after the deadline fails,
/// even if it succeeded.
///
/// The operation is dropped at the deadline, so that no further command of it is sent. Both drivers
/// allow that: a Mongo connection with an unanswered command is closed, not reused.
pub(super) async fn with_timeout<T>(
    milliseconds: Duration,
    operation: impl Future<Output = Result<T>>,
) -> Result<T> {
    let timeout = timeout_of(milliseconds);
    let start = Instant::now();
    let result = tokio::time::timeout(timeout, operation)
        .await
        .unwrap_or(Err(ERR_DEADLINE_EXCEEDED))?;
    if start.elapsed() >= timeout {
        return Err(ERR_DEADLINE_EXCEEDED);
    }
    Ok(result)
}
