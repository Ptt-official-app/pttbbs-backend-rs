use super::queue::queue_task;
use crate::dbcs::{integrate_comments, parse_comments};
use crate::gocompat::Bytes;
use crate::gocompat::error::{Error, Result};
use crate::pttbbs::bbs::{ArticleID, BBoardID, UUserID};
use crate::schema::{remove_comment_ids, update_article_comments_by_article_id, update_comments};
use crate::types::NanoTS;

#[derive(Debug, Clone)]
pub struct CommentQueue {
    pub bboard_id: BBoardID,
    pub article_id: ArticleID,
    pub owner_id: UUserID,
    pub comment_dbcs: Bytes,
    pub article_create_time: NanoTS,
    pub article_mtime: NanoTS,
    pub update_nano_ts: NanoTS,
}

/// Go's `QueueCommentDBCS`. An error means that the comments will not be stored.
pub fn queue_comment_dbcs(q: CommentQueue) -> Result<()> {
    let name = format!("board={} article={}", q.bboard_id, q.article_id);
    let context = format!("process comments {name}");
    let task = async move {
        process_comment_queue(&q)
            .await
            .map_err(|e| Error::from_display(format!("{context}: {e}")))
    };
    queue_task(task)
        .inspect_err(|e| tracing::warn!("queue: unable to enqueue comments: {name}: {e}"))
}

/// We use the last time as the reference time to obtain stable timestamps. (It is from the first
/// comments, assuming that they do not change a lot. The mtime changes frequently and may result
/// in unstable timestamps.)
pub async fn process_comment_queue(q: &CommentQueue) -> Result<()> {
    let comments = parse_comments(&q.owner_id, &q.comment_dbcs, &q.comment_dbcs);
    if comments.is_empty() {
        return Ok(());
    }

    let (to_add_comments, to_delete_comments) = integrate_comments(
        &q.bboard_id,
        &q.article_id,
        comments,
        q.article_create_time,
        q.article_mtime,
        false,
        true,
    )
    .await?;

    let to_remove_comment_ids = to_delete_comments.into_iter().map(|each| each.comment_id);
    remove_comment_ids(
        &q.bboard_id,
        &q.article_id,
        &to_remove_comment_ids.collect(),
        q.update_nano_ts,
        "not-in-file",
    )
    .await?;
    update_comments(&to_add_comments, q.update_nano_ts).await?;
    update_article_comments_by_article_id(&q.bboard_id, &q.article_id, q.update_nano_ts).await
}
