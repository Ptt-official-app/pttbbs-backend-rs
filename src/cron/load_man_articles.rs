use super::{ShutdownSignal, is_done, load_board_ids, run_recovered, sleep_ctx};
use crate::api::deserialize_pb_man_articles_and_update_db;
use crate::gocompat::Duration;
use crate::gocompat::error::Result;
use crate::mand::{self, ListRequest};
use crate::pttbbs::bbs::BBoardID;
use crate::schema::ManArticleSummary;
use crate::types::{EXPIRE_HTTP_REQUEST_TS, ManArticleID, now_nano_ts};

pub async fn retry_load_man_articles(ctx: ShutdownSignal) -> Result<()> {
    while !is_done(&ctx) {
        tracing::info!("RetryLoadManArticles: to LoadManArticles");
        run_recovered("RetryLoadManArticles", load_man_articles()).await;
        tracing::info!("RetryLoadManArticles: to sleep 1 min");
        if !sleep_ctx(&ctx, Duration::from_secs(60)).await {
            break;
        }
    }
    Ok(())
}

pub async fn load_man_articles() -> Result<()> {
    let mut next_brdname = String::new();
    let mut count = 0;
    loop {
        let (board_ids, new_next_brdname) = load_board_ids(&next_brdname).await?;
        for each in &board_ids {
            if load_man_articles_of_board(&each.bboard_id).await.is_ok() {
                count += 1;
            }
        }

        if new_next_brdname.is_empty() {
            tracing::info!("cron.LoadManArticles: load {count} boards");
            return Ok(());
        }
        next_brdname = new_next_brdname;
    }
}

/// `loadManArticles`
pub(super) async fn load_man_articles_of_board(board_id: &BBoardID) -> Result<()> {
    let loaded = load_man_articles_core(board_id, &ManArticleID::default()).await;
    loaded.inspect_err(|e| {
        tracing::error!("cron.loadManArticles: unable to loadManArticles: e: {e}")
    })?;
    Ok(())
}

/// Stores a directory of the digest with everything below it, and returns the number of entries. It
/// only fails for the directory itself.
pub(super) async fn load_man_articles_core(
    board_id: &BBoardID,
    level_idx: &ManArticleID,
) -> Result<usize> {
    let entries = load_directory(board_id, level_idx).await?;
    let mut count = entries.len();

    // A list of what is left, because the depth is up to mand and a recursion of futures overflows
    // the stack.
    let mut directories: Vec<_> = subdirectories(entries).collect();
    while let Some(directory) = directories.pop() {
        match load_directory(board_id, &directory.article_id).await {
            Ok(entries) => {
                count += entries.len();
                directories.extend(subdirectories(entries));
            }
            Err(e) => tracing::error!(
                "cron.loadManArticlesCore: unable to loadManArticlesCore: boardID: {board_id} path: {} each: {} e: {e}",
                directory.level_idx,
                directory.article_id,
            ),
        }
    }
    Ok(count)
}

/// The last one is the next to load.
fn subdirectories(entries: Vec<ManArticleSummary>) -> impl Iterator<Item = ManArticleSummary> {
    entries.into_iter().rev().filter(|each| each.is_dir)
}

async fn load_directory(
    board_id: &BBoardID,
    level_idx: &ManArticleID,
) -> Result<Vec<ManArticleSummary>> {
    let request = ListRequest {
        board_name: board_id.to_brdname(),
        path: level_idx.0.clone(),
    };
    // a hung mand must not block the cron forever.
    let timeout = Duration::from_secs(EXPIRE_HTTP_REQUEST_TS.get() as i64).to_std();
    let reply = mand::cli().list(request, Some(timeout)).await?;

    // update to db
    let update_nano_ts = now_nano_ts();
    deserialize_pb_man_articles_and_update_db(board_id, level_idx, &reply.entries, update_nano_ts)
        .await
}
