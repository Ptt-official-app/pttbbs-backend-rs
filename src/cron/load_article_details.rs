use super::{
    ERR_PANIC, N_ARTICLE_DETAILS, ShutdownSignal, is_done, load_board_ids, seconds_text, sleep_ctx,
};
use crate::api::{Context, try_get_article_content_info};
use crate::gocompat::Duration;
use crate::gocompat::error::Result;
use crate::gocompat::panic::{panic_message, recover};
use crate::pttbbs::bbs::{ArticleID, BBoardID};
use crate::schema::{ArticleDetailSummary, get_article_detail_summaries};
use crate::types::SLEEP_RETRY_LOAD_ARTICLE_DETAILS_TS_DURATION;

pub async fn retry_load_article_details(ctx: ShutdownSignal) -> Result<()> {
    if !sleep_ctx(&ctx, Duration::from_secs(20)).await {
        return Ok(());
    }
    while !is_done(&ctx) {
        tracing::info!("RetryLoadArticleDetails: to LoadArticleDetails");
        let _ = load_article_details().await;
        let duration = SLEEP_RETRY_LOAD_ARTICLE_DETAILS_TS_DURATION.get();
        tracing::info!(
            "RetryLoadArticleDetails: to sleep {} seconds",
            seconds_text(duration)
        );
        if !sleep_ctx(&ctx, duration).await {
            break;
        }
    }
    Ok(())
}

pub async fn load_article_details() -> Result<()> {
    let mut next_brdname = String::new();
    let mut count = 0;
    loop {
        let (board_ids, new_next_brdname) = load_board_ids(&next_brdname).await?;
        for each in &board_ids {
            if load_article_details_of_board(&each.bboard_id).await.is_ok() {
                count += 1;
            }
        }

        if new_next_brdname.is_empty() {
            tracing::info!("cron.LoadArticleDetails: load {count} boards");
            return Ok(());
        }
        next_brdname = new_next_brdname;
    }
}

/// `loadArticleDetails`: also asks for the articles that are marked as deleted.
pub(super) async fn load_article_details_of_board(board_id: &BBoardID) -> Result<()> {
    let mut next_idx = String::new();
    let mut count = 0;
    loop {
        let (summaries, new_next_idx) = load_page(board_id, &next_idx).await?;
        for each in &summaries {
            if each.mtime <= each.content_mtime && each.mtime < each.content_update_nano_ts {
                continue;
            }
            let loaded = try_load_article_content(&each.bboard_id, &each.article_id).await;
            if loaded.is_ok() {
                count += 1;
            }
        }

        if new_next_idx.is_empty() {
            tracing::info!("loadArticleDetails: boardID: {board_id} loaded {count} articles");
            return Ok(());
        }
        next_idx = new_next_idx;
    }
}

async fn load_page(
    board_id: &BBoardID,
    start_idx: &str,
) -> Result<(Vec<ArticleDetailSummary>, String)> {
    let limit = N_ARTICLE_DETAILS + 1;
    let summaries = get_article_detail_summaries(board_id, start_idx, false, limit, true).await?;
    let mut summaries = summaries.into_vec();

    let next_summaries = summaries.split_off(summaries.len().min(N_ARTICLE_DETAILS as usize));
    let next = next_summaries.into_iter().next();
    Ok((summaries, next.map(|next| next.idx).unwrap_or_default()))
}

/// `tryGetArticleContentInfo`: a panic only fails this article.
async fn try_load_article_content(board_id: &BBoardID, article_id: &ArticleID) -> Result<()> {
    let (user_id, c) = ("SYSOP".into(), Context::default());
    let load = try_get_article_content_info(&user_id, board_id, article_id, &c, true, false, false);
    match recover(load).await {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(failure)) => {
            let Some(e) = failure.error else {
                return Ok(());
            };
            tracing::error!(
                "cron.tryGetArticleContentInfo: unable get article content info: boardID: {board_id} articleID: {article_id} e: {e}"
            );
            Err(e)
        }
        Err(panic) => {
            let e = panic_message(&*panic);
            tracing::error!(
                "cron.tryGetArticleContentInfo (panic): boardID: {board_id} articleID: {article_id} e: {e}"
            );
            Err(ERR_PANIC)
        }
    }
}
