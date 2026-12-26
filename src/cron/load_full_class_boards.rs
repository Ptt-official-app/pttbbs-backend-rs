use std::collections::BTreeMap;

use super::{N_BOARDS, ShutdownSignal, check_status_code, is_done};
use crate::api::deserialize_boards_and_update_db;
use crate::gocompat::error::Result;
use crate::gocompat::{Duration, Slice};
use crate::pttbbs::api::{
    LOAD_FULL_CLASS_BOARDS_R, LoadFullClassBoardsParams, LoadFullClassBoardsResult,
};
use crate::pttbbs::ptttype::Bid;
use crate::schema::BoardSummary;
use crate::types::now_nano_ts;
use crate::utils::backend_get;

/// Unlike the other loops, it does not wake up when `ctx` is done.
pub async fn retry_load_full_class_boards(ctx: ShutdownSignal) -> Result<()> {
    while !is_done(&ctx) {
        tracing::info!("RetryLoadFullClassBoards: to LoadFullClassBoards");
        let _ = load_full_class_boards().await;
        if is_done(&ctx) {
            break;
        }
        tracing::info!("RetryLoadFullClassBoards: to sleep 1 hr");
        tokio::time::sleep(Duration::from_secs(60 * 60).to_std()).await;
    }
    Ok(())
}

pub async fn load_full_class_boards() -> Result<()> {
    let mut next_bid = Bid(1);
    let mut count = 0;
    loop {
        let page = load_full_class_boards_page(next_bid).await;
        let (board_summaries, new_next_bid) = page.inspect_err(|e| {
            let next_bid = next_bid.0;
            tracing::error!(
                "cron.LoadFullClassBoards: unable to loadFullClassBoards: nextBid: {next_bid} e: {e}"
            )
        })?;
        count += board_summaries.len();

        if new_next_bid == Bid(0) {
            tracing::info!("cron.LoadFullClassBoards: load classes: {count}");
            return Ok(());
        }
        next_bid = new_next_bid;
    }
}

/// `loadFullClassBoards`: the boards of a page, and where the next one starts.
pub(super) async fn load_full_class_boards_page(
    start_bid: Bid,
) -> Result<(Slice<BoardSummary>, Bid)> {
    // backend load-full-class-boards
    let params = LoadFullClassBoardsParams {
        start_bid,
        n_boards: N_BOARDS,
        is_system: true,
    };
    let (status_code, result_b) =
        backend_get(None, LOAD_FULL_CLASS_BOARDS_R, &params, BTreeMap::new()).await;
    let result_b: LoadFullClassBoardsResult = result_b?;
    check_status_code(status_code)?;

    // update to db
    let board_summaries = deserialize_boards_and_update_db(&result_b.boards, now_nano_ts());
    Ok((board_summaries.await?, result_b.next_bid))
}
