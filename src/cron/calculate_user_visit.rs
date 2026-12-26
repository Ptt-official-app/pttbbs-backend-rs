use super::{ShutdownSignal, is_done, sleep_ctx};
use crate::gocompat::Duration;
use crate::gocompat::error::Result;
use crate::schema::{calculate_all_user_visit_counts, set_user_visit_count};

/// Counts the visits every 10 minutes.
pub async fn retry_calculate_user_visit(ctx: ShutdownSignal) -> Result<()> {
    while !is_done(&ctx) {
        tracing::info!("RetryCalculateUserVisit: to calculate user visit");
        calculate_user_visit().await;
        tracing::info!("RetryCalculateUserVisit: to sleep 10 mins");
        if !sleep_ctx(&ctx, Duration::from_secs(10 * 60)).await {
            break;
        }
    }
    Ok(())
}

/// get user visit count from db
/// and set to redis
pub async fn calculate_user_visit() {
    let count = match calculate_all_user_visit_counts().await {
        Ok(count) => count,
        Err(e) => {
            tracing::info!("get error in calculate user visit count {e}");
            return;
        }
    };
    // set to redis
    if let Err(e) = set_user_visit_count(count).await {
        tracing::info!("set to redis  {e}");
    }
}
