use std::panic::resume_unwind;

use super::ARTICLE_LOCK_TS_DURATION;
use crate::gocompat::error::Result;
use crate::gocompat::panic::recover;
use crate::schema::{try_lock, unlock};

/// The lock of an article. Nobody else processes the article while it is held.
pub struct ArticleLock {
    key: String,
    token: String,
}

impl ArticleLock {
    /// Fails at once if someone else holds it.
    pub async fn take(key: String) -> Result<Self> {
        let token = try_lock(&key, ARTICLE_LOCK_TS_DURATION).await?;
        Ok(ArticleLock { key, token })
    }

    /// Gives the lock back after `work`, also when it panics, like Go's `defer`.
    pub async fn hold_during<T>(self, work: impl Future<Output = T>) -> T {
        let result = recover(work).await;
        let _ = unlock(&self.key, &self.token).await;
        result.unwrap_or_else(|panic| resume_unwind(panic))
    }
}
