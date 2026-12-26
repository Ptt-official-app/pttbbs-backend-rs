use std::collections::BTreeMap;

use super::{N_BOARDS, ShutdownSignal, check_status_code, is_done, sleep_ctx};
use crate::api::deserialize_board_details_and_update_db;
use crate::gocompat::error::Result;
use crate::gocompat::{Duration, Slice};
use crate::pttbbs::api::{
    LOAD_GENERAL_BOARD_DETAILS_R, LoadGeneralBoardDetailsParams, LoadGeneralBoardDetailsResult,
};
use crate::schema::BoardDetail;
use crate::types::now_nano_ts;
use crate::utils::backend_get;

pub async fn retry_load_general_boards(ctx: ShutdownSignal) -> Result<()> {
    while !is_done(&ctx) {
        tracing::info!("RetryLoadGeneralBoards: to LoadGeneralBoards");
        let _ = load_general_boards().await;
        tracing::info!("RetryLoadGeneralBoards: to sleep 1 min");
        if !sleep_ctx(&ctx, Duration::from_secs(60)).await {
            break;
        }
    }
    Ok(())
}

pub async fn load_general_boards() -> Result<()> {
    let mut next_idx = String::new();
    let mut count = 0;
    loop {
        let page = load_general_boards_page(&next_idx).await;
        let (board_details, new_next_idx) = page.inspect_err(|e| {
            tracing::error!(
                "cron.LoadGeneralBoards: unable to loadGeneralBoards: nextIdx: {next_idx} e: {e}"
            )
        })?;
        count += board_details.len();

        if new_next_idx.is_empty() {
            tracing::info!("cron.LoadGeneralBoards: load {count} boards");
            return Ok(());
        }
        next_idx = new_next_idx;
    }
}

/// `loadGeneralBoards`: the boards of a page, and where the next one starts.
pub(super) async fn load_general_boards_page(
    start_idx: &str,
) -> Result<(Slice<BoardDetail>, String)> {
    // backend load-general-boards
    let params = LoadGeneralBoardDetailsParams {
        start_idx: start_idx.to_string(),
        n_boards: N_BOARDS,
        asc: true,
        is_system: true,
    };
    let (status_code, result_b) =
        backend_get(None, LOAD_GENERAL_BOARD_DETAILS_R, &params, BTreeMap::new()).await;
    let result_b: LoadGeneralBoardDetailsResult = result_b?;
    check_status_code(status_code)?;

    // update to db
    let board_details = deserialize_board_details_and_update_db(&result_b.boards, now_nano_ts());
    Ok((board_details.await?, result_b.next_idx))
}
