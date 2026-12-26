use std::collections::{BTreeMap, HashMap};

use super::{
    INVALID_LOAD_GENERAL_ARTICLES_NEXT_IDX_PTT, N_ARTICLES, ShutdownSignal, is_done,
    load_board_ids, seconds_text, sleep_ctx,
};
use crate::api::deserialize_articles_and_update_db;
use crate::gocompat::error::Result;
use crate::gocompat::{Duration, Slice};
use crate::pttbbs::api::{
    LOAD_BOTTOM_ARTICLES_R, LOAD_GENERAL_ARTICLES_R, LoadBottomArticlesResult,
    LoadGeneralArticlesParams, LoadGeneralArticlesResult,
};
use crate::pttbbs::bbs::BBoardID;
use crate::schema::{ArticleSummaryWithRegex, delete_articles_by_board_id};
use crate::types::{NanoTS, SLEEP_RETRY_LOAD_GENERAL_ARTICLES_TS_DURATION, now_nano_ts};
use crate::utils::{NO_PARAMS, backend_get, merge_url};

pub async fn retry_load_general_articles(ctx: ShutdownSignal) -> Result<()> {
    if !sleep_ctx(&ctx, Duration::from_secs(10)).await {
        return Ok(());
    }
    while !is_done(&ctx) {
        tracing::info!("RetryLoadGeneralArticles: to LoadGeneralArticles");
        let _ = load_general_articles().await;
        let duration = SLEEP_RETRY_LOAD_GENERAL_ARTICLES_TS_DURATION.get();
        tracing::info!(
            "RetryLoadGeneralArticles: to sleep {} seconds",
            seconds_text(duration)
        );
        if !sleep_ctx(&ctx, duration).await {
            break;
        }
    }
    Ok(())
}

pub async fn load_general_articles() -> Result<()> {
    let mut next_brdname = String::new();
    let mut count = 0;
    loop {
        let page = load_board_ids(&next_brdname).await;
        let (board_ids, new_next_brdname) = page.inspect_err(|e| {
            tracing::error!("cron.LoadGeneralArticles: unable to GetBoardIDs: e: {e}")
        })?;
        for each in &board_ids {
            if load_general_articles_ptt(&each.bboard_id).await.is_ok() {
                count += 1;
            }
        }

        if new_next_brdname.is_empty() {
            tracing::info!("cron.LoadGeneralArticles: load {count} boards");
            return Ok(());
        }
        next_brdname = new_next_brdname;
    }
}

/// Stores the articles of a board, and marks those as deleted that are not on it any more. Nothing
/// is marked unless every page and the bottom articles are stored.
pub(super) async fn load_general_articles_ptt(board_id: &BBoardID) -> Result<()> {
    let mut next_idx = String::new();
    let update_nano_ts = now_nano_ts();
    loop {
        let page = load_general_articles_core_ptt(board_id, &next_idx, update_nano_ts).await;
        let (_, new_next_idx) = page.inspect_err(|e| {
            tracing::error!(
                "cron.loadGeneralArticlesPtt: unable to loadGeneralArticlesCorePtt: board: {board_id} nextIdx: {next_idx} e: {e}"
            )
        })?;
        if new_next_idx == INVALID_LOAD_GENERAL_ARTICLES_NEXT_IDX_PTT {
            break;
        }
        next_idx = new_next_idx;
    }

    let bottom = load_bottom_articles_ptt(board_id, now_nano_ts()).await;
    bottom.inspect_err(|e| {
        tracing::error!(
            "cron.loadGeneralArticlesPtt: unable to loadBottomArticles: boardID: {board_id} e: {e}"
        )
    })?;

    let deleted = delete_articles_by_board_id(board_id, update_nano_ts).await;
    deleted.inspect_err(|e| {
        tracing::error!(
            "cron.loadGeneralArticlesPtt: unable to delete previous articles: boardID: {board_id} e: {e}"
        )
    })
}

/// The articles of a page, and where the next one starts.
pub(super) async fn load_general_articles_core_ptt(
    board_id: &BBoardID,
    start_idx: &str,
    update_nano_ts: NanoTS,
) -> Result<(Slice<ArticleSummaryWithRegex>, String)> {
    // backend load-general-articles
    let params = LoadGeneralArticlesParams {
        start_idx: start_idx.to_string(),
        n_articles: N_ARTICLES,
        desc: true,
        is_system: true,
    };
    let url_map = HashMap::from([("bid", board_id.0.clone())]);
    let url = merge_url(&url_map, LOAD_GENERAL_ARTICLES_R);
    let (status_code, result_b) = backend_get(None, &url, &params, BTreeMap::new()).await;
    let result_b: LoadGeneralArticlesResult = result_b?;
    if status_code != 200 {
        return Ok(Default::default());
    }

    let article_summaries =
        deserialize_articles_and_update_db(&result_b.articles, update_nano_ts, false).await?;
    Ok((article_summaries, result_b.next_idx))
}

pub(super) async fn load_bottom_articles_ptt(
    board_id: &BBoardID,
    update_nano_ts: NanoTS,
) -> Result<()> {
    // backend load-bottom-articles
    let url_map = HashMap::from([("bid", board_id.0.clone())]);
    let url = merge_url(&url_map, LOAD_BOTTOM_ARTICLES_R);
    let (status_code, result_b) = backend_get(None, &url, &NO_PARAMS, BTreeMap::new()).await;
    let result_b: LoadBottomArticlesResult = result_b?;
    if status_code != 200 {
        return Ok(());
    }

    deserialize_articles_and_update_db(&result_b.articles, update_nano_ts, true).await?;
    Ok(())
}
