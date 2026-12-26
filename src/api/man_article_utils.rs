use super::{ArticleLock, Context, ERR_NO_ARTICLE};
use crate::dbcs::{parse_content_blocks, parse_content_str};
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::mand::{self, ArticleRequest};
use crate::pttbbs::bbs::{ArticleID, BBoardID, UUserID};
use crate::schema::{
    self, ManArticleContentInfo, ManArticleDetailSummary, ManArticleSummary,
    get_man_article_content_info, get_man_article_detail_summary, new_man_article_summary_from_pb,
    update_man_article_content_mtime, update_man_article_summaries, update_man_content_blocks,
};
use crate::types::{ManArticleID, NanoTS, Rune, now_nano_ts};

type Lines = Slice<Slice<Option<Rune>>>;

/// Does nothing without a `content_md5`: the content is the stored one then.
pub async fn update_man_article_content_info(
    board_id: &BBoardID,
    article_id: &ManArticleID,
    content: &Lines,
    content_md5: &str,
    update_nano_ts: NanoTS,
) -> Result<()> {
    if content_md5.is_empty() {
        return Ok(());
    }

    let (content_id, content_blocks) = parse_content_blocks(
        board_id,
        &ArticleID(article_id.0.clone()),
        content.clone(),
        content_md5,
        update_nano_ts,
    );
    update_man_content_blocks(&content_blocks, update_nano_ts).await?;

    let content_info = ManArticleContentInfo {
        content_md5: content_md5.to_string(),
        content_id,
        content_update_nano_ts: update_nano_ts,
        ..Default::default()
    };
    schema::update_man_article_content_info(board_id, article_id, &content_info).await
}

pub async fn deserialize_pb_man_articles_and_update_db(
    board_id: &BBoardID,
    level_idx: &ManArticleID,
    entries: &[mand::Entry],
    update_nano_ts: NanoTS,
) -> Result<Vec<ManArticleSummary>> {
    let entries = entries.iter().enumerate();
    let article_summaries: Vec<_> = entries
        .map(|(idx, each)| {
            let idx = idx as isize;
            new_man_article_summary_from_pb(each, board_id, level_idx, update_nano_ts, idx)
        })
        .collect();
    update_man_article_summaries(&article_summaries, update_nano_ts).await?;
    Ok(article_summaries)
}

pub fn man_article_lock_key(board_id: &BBoardID, article_id: &ManArticleID) -> String {
    format!("m:{board_id}:{article_id}")
}

/// What [`try_get_man_article_content_info`] returns.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ManArticleContent {
    pub content: Lines,
    pub content_md5: String,
    pub article_detail_summary: ManArticleDetailSummary,
}

/// The content from the db, or from mand if the article has changed.
pub async fn try_get_man_article_content_info(
    _user_id: &UUserID,
    bboard_id: &BBoardID,
    article_id: &ManArticleID,
    _c: &Context,
    _is_system: bool,
    is_content: bool,
) -> Result<ManArticleContent> {
    let stored = get_man_article_detail_summary(bboard_id, article_id).await?;
    let article_detail_summary = stored.ok_or(ERR_NO_ARTICLE)?;

    // already update-to-date
    let mtime = article_detail_summary.mtime;
    let (content, content_md5) = if mtime <= article_detail_summary.content_mtime
        && mtime < article_detail_summary.content_update_nano_ts
    {
        stored_content(bboard_id, article_id, is_content).await?
    } else {
        let lock = ArticleLock::take(man_article_lock_key(bboard_id, article_id)).await?;
        let fetch = fetch_content(bboard_id, article_id, &article_detail_summary, is_content);
        lock.hold_during(fetch).await?
    };
    Ok(ManArticleContent {
        content,
        content_md5,
        article_detail_summary,
    })
}

async fn stored_content(
    bboard_id: &BBoardID,
    article_id: &ManArticleID,
    is_content: bool,
) -> Result<(Lines, String)> {
    let info = get_man_article_content_info(bboard_id, article_id, is_content).await?;
    let info = info.expect("the article is not in the db");
    Ok((info.content, info.content_md5))
}

async fn fetch_content(
    bboard_id: &BBoardID,
    article_id: &ManArticleID,
    article_detail_summary: &ManArticleDetailSummary,
    is_content: bool,
) -> Result<(Lines, String)> {
    let request = ArticleRequest {
        board_name: bboard_id.to_brdname(),
        path: article_id.0.clone(),
        max_length: -1,
        ..Default::default()
    };
    let reply = mand::cli().article(request, None).await.inspect_err(|e| {
        tracing::error!(
            "unable to get content: boardID: {bboard_id} articleID: {article_id} e: {e}"
        )
    })?;

    // XXX possibly the article is deleted. Need to check error-code and mark the article as
    // deleted.
    if reply.content.is_empty() {
        tracing::error!("no article: boardID: {bboard_id} articleID: {article_id}");
        return Err(ERR_NO_ARTICLE);
    }

    let update_nano_ts = now_nano_ts();
    let parsed = parse_content_str(&reply.content, &article_detail_summary.content_md5, false);
    let mut content = (parsed.content, parsed.content_md5);
    update_man_article_content_info(
        bboard_id,
        article_id,
        &content.0,
        &content.1,
        update_nano_ts,
    )
    .await?;
    if content.1.is_empty() {
        content = stored_content(bboard_id, article_id, is_content).await?;
    }

    // everything is good, update content-mtime
    let mtime = article_detail_summary.mtime;
    let _ = update_man_article_content_mtime(bboard_id, article_id, mtime).await;

    Ok(content)
}
