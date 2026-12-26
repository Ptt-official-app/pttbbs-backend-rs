use super::{ShutdownSignal, is_done, load_board_ids, run_recovered, sleep_ctx};
use crate::api::{Context, try_get_man_article_content_info};
use crate::gocompat::Duration;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::BBoardID;
use crate::schema::get_man_article_detail_summaries;
use crate::types::ManArticleID;

pub async fn retry_load_man_article_details(ctx: ShutdownSignal) -> Result<()> {
    while !is_done(&ctx) {
        tracing::info!("RetryLoadManArticleDetails: to LoadManArticleDetails");
        run_recovered("RetryLoadManArticleDetails", load_man_article_details()).await;
        tracing::info!("RetryLoadManArticleDetails: to sleep 1 min");
        if !sleep_ctx(&ctx, Duration::from_secs(60)).await {
            break;
        }
    }
    Ok(())
}

pub async fn load_man_article_details() -> Result<()> {
    let mut next_brdname = String::new();
    let mut count = 0;
    loop {
        let (board_ids, new_next_brdname) = load_board_ids(&next_brdname).await?;
        for each in &board_ids {
            let root = ManArticleID::default();
            let loaded = load_man_article_details_of_board(&each.bboard_id, &root).await;
            if loaded.is_ok() {
                count += 1;
            }
        }

        if new_next_brdname.is_empty() {
            // Go spells it like this.
            tracing::info!("cron.LoadMainArticleDetails: load {count} boards");
            return Ok(());
        }
        next_brdname = new_next_brdname;
    }
}

/// `loadManArticleDetails`: the changed articles of a directory, and then those below it. It only
/// fails for the directory itself.
pub(super) async fn load_man_article_details_of_board(
    board_id: &BBoardID,
    level_idx: &ManArticleID,
) -> Result<()> {
    // Not a recursion, like `load_man_articles_core`.
    let mut directories = load_directory_details(board_id, level_idx).await?;
    while let Some(directory) = directories.pop() {
        let subdirectories = load_directory_details(board_id, &directory).await;
        directories.extend(subdirectories.unwrap_or_default());
    }
    Ok(())
}

/// Returns the directories in it. The last one is the next to load.
async fn load_directory_details(
    board_id: &BBoardID,
    level_idx: &ManArticleID,
) -> Result<Vec<ManArticleID>> {
    let summaries = get_man_article_detail_summaries(board_id, level_idx).await?;
    let (user_id, c) = ("SYSOP".into(), Context::default());
    for each in summaries.iter().filter(|each| !each.is_dir) {
        if each.mtime <= each.content_mtime && each.mtime < each.content_update_nano_ts {
            continue;
        }
        let (board_id, article_id) = (&each.bboard_id, &each.article_id);
        let _ =
            try_get_man_article_content_info(&user_id, board_id, article_id, &c, true, false).await;
    }

    let directories = summaries.into_iter().rev().filter(|each| each.is_dir);
    Ok(directories.map(|each| each.article_id).collect())
}
