use super::{ShutdownSignal, is_done, seconds_text, sleep_ctx};
use crate::api::{
    Context, refresh_brdname_black_list_map, refresh_brdname_white_list_map,
    try_load_ptt_web_popular_boards,
};
use crate::gocompat::Duration;
use crate::gocompat::error::Result;
use crate::types::SLEEP_RETRY_LOAD_POPULAR_BOARDS_TS_DURATION;

/// Also reads the lists of boards from their files, once before the first round.
pub async fn retry_load_popular_boards(ctx: ShutdownSignal) -> Result<()> {
    if !sleep_ctx(&ctx, Duration::from_secs(5)).await {
        return Ok(());
    }

    log_refresh("BRDNAME_WHITE_LIST_MAP", refresh_brdname_white_list_map());
    log_refresh("BRDNAME_BLACK_LIST_MAP", refresh_brdname_black_list_map());

    while !is_done(&ctx) {
        tracing::info!("RetryLoadPopularBoards: to LoadPopularBoards");
        let _ = load_popular_boards().await;
        let duration = SLEEP_RETRY_LOAD_POPULAR_BOARDS_TS_DURATION.get();
        tracing::info!(
            "RetryLoadPopularBoards: to sleep {} seconds",
            seconds_text(duration)
        );
        if !sleep_ctx(&ctx, duration).await {
            break;
        }
    }
    Ok(())
}

fn log_refresh(name: &str, refreshed: Result<usize>) {
    let n_boards = refreshed.unwrap_or_else(|e| {
        tracing::warn!("RetryLoadPopularBoards: unable to refresh {name}: e: {e}");
        0
    });
    tracing::info!("RetryLoadPopularBoards: refresh {n_boards} board-ids in {name}");
}

pub async fn load_popular_boards() -> Result<()> {
    let board_summaries = try_load_ptt_web_popular_boards(&Context::default()).await;
    let board_summaries = board_summaries.inspect_err(|e| {
        tracing::error!("cron.LoadPopularBoards: unable to LoadPopularBoards: e: {e}")
    })?;
    let count = board_summaries.len();
    tracing::info!("cron.LoadPopularBoards: boardSummaries: {count}");
    Ok(())
}
