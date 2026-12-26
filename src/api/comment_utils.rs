use std::collections::{BTreeMap, HashMap};

use super::{
    ApiResult, ArticleContent, ArticleLock, Context, OrFail, OrFailWithStatus, article_lock_key,
    edit_article_compile_content, split_parsed_content, update_article_content_info,
};
use crate::dbcs::parse_content;
use crate::gocompat::error::Result;
use crate::gocompat::{Bytes, Slice};
use crate::pttbbs::api::{EDIT_ARTICLE_R, EditArticleParams, EditArticleResult};
use crate::pttbbs::bbs::{ArticleID, BBoardID};
use crate::queue::{CommentQueue, process_comment_queue};
use crate::schema::{
    ArticleDetailSummary, ArticleFirstComments, Comment, CommentDBCS, update_article_content_mtime,
    update_article_first_comments, update_comments,
};
use crate::types::{NanoTS, now_nano_ts, time4_to_nano_ts};
use crate::utils::{backend_post, merge_url};

/// Does nothing if the comments are those of the article.
pub async fn try_update_first_comments(
    first_comments: &[Comment],
    first_comments_md5: &str,
    first_comments_update_nano_ts: NanoTS,
    article_detail_summary: &ArticleDetailSummary,
) -> Result<()> {
    if first_comments_md5 == article_detail_summary.first_comments_md5 {
        return Ok(());
    }

    update_comments(first_comments, first_comments_update_nano_ts).await?;

    update_article_first_comments(&ArticleFirstComments {
        bboard_id: article_detail_summary.bboard_id.clone(),
        article_id: article_detail_summary.article_id.clone(),
        first_comments_md5: first_comments_md5.to_string(),
        first_comments_update_nano_ts,
        ..Default::default()
    })
    .await
}

pub async fn try_update_comments(comments: &[Comment], update_nano_ts: NanoTS) -> Result<()> {
    update_comments(comments, update_nano_ts).await
}

/// The lines of all comments.
pub(super) fn comment_dbcss_to_comments_dbcs(comment_dbcss: &[CommentDBCS]) -> Slice<Bytes> {
    let lines = comment_dbcss.iter().flat_map(|each| lines(&each.dbcs));
    lines.collect()
}

/// `bytes.Split(dbcs, []byte{'\n'})`. The only line of nil is nil, which is `null` in the request to
/// go-pttbbs. Every other line without text is empty.
pub(super) fn lines(dbcs: &Bytes) -> impl Iterator<Item = Bytes> {
    let is_nil = dbcs.is_nil();
    let lines = dbcs.split(|c| *c == b'\n');
    lines.map(move |line| if is_nil { Bytes::nil() } else { line.into() })
}

/// Writes the article to go-pttbbs after the stored comments have changed. `old` is what
/// `edit_article_get_article_content_info` returned.
pub async fn post_update_comments(
    board_id: &BBoardID,
    article_id: &ArticleID,
    old: &mut ArticleContent,
    c: &Context,
) -> ApiResult<()> {
    let content = edit_article_compile_content(
        board_id,
        article_id,
        &mut old.info.content,
        &mut old.info.content_prefix,
        &old.info.signature_dbcs,
    );
    let content = content.await.or_fail(500)?;

    let lock = ArticleLock::take(article_lock_key(board_id, article_id)).await;
    let edit = edit_article(board_id, article_id, content, old, c);
    lock.or_fail(500)?.hold_during(edit).await
}

async fn edit_article(
    board_id: &BBoardID,
    article_id: &ArticleID,
    content: Slice<Bytes>,
    old: &ArticleContent,
    c: &Context,
) -> ApiResult<()> {
    let params = EditArticleParams {
        old_sz: old.file_size,
        old_sum: old.hash,
        content,
        ..Default::default()
    };
    let url_map = HashMap::from([("bid", board_id.0.clone()), ("aid", article_id.0.clone())]);
    let url = merge_url(&url_map, EDIT_ARTICLE_R);
    let result_b = backend_post(c.request(), &url, &params, BTreeMap::new()).await;
    let result_b: EditArticleResult = result_b.or_fail_with_status()?;

    let update_nano_ts = now_nano_ts();
    let (info, comment_dbcs) = split_parsed_content(parse_content(&result_b.content, ""));
    update_article_content_info(board_id, article_id, &info, update_nano_ts)
        .await
        .or_fail(500)?;

    let content_mtime = time4_to_nano_ts(result_b.mtime);
    let _ = update_article_content_mtime(board_id, article_id, content_mtime).await;

    let _ = process_comment_queue(&CommentQueue {
        bboard_id: board_id.clone(),
        article_id: article_id.clone(),
        owner_id: old.article_detail_summary.owner.clone(),
        comment_dbcs,
        article_create_time: old.article_detail_summary.create_time,
        article_mtime: content_mtime,
        update_nano_ts,
    })
    .await;
    Ok(())
}
