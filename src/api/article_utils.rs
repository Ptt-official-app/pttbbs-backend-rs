use std::collections::{BTreeMap, HashMap};

use super::{
    ApiResult, ArticleLock, Context, ERR_ALREADY_DELETED, ERR_NO_ARTICLE, Failure,
    GET_ARTICLE_CONTENT_INFO_TOO_SOON_NANO_TS, OrFail, OrFailWithStatus, guest_id,
    try_update_first_comments,
};
use crate::boardd;
use crate::dbcs::{
    FirstComments, ParsedContent, parse_content, parse_content_blocks, parse_first_comments,
};
use crate::gocompat::error::Result;
use crate::gocompat::{Bytes, Slice};
use crate::pttbbs::api::{
    GET_ARTICLE_R, GetArticleParams, GetArticleResult, LOAD_GENERAL_ARTICLES_R,
    LoadGeneralArticlesParams, LoadGeneralArticlesResult,
};
use crate::pttbbs::bbs::{self, ArticleID, BBoardID, UUserID, serialize_article_idx_str};
use crate::pttbbs::cmsys::Fnv64_t;
use crate::pttbbs::types::Time4;
use crate::queue::{CommentQueue, process_comment_queue, queue_comment_dbcs};
use crate::schema::{
    self, ArticleContentInfo, ArticleDetailSummary, ArticleSummaryWithRegex, UserReadArticle,
    get_article_content_info, get_article_detail_summary, get_article_n_comments_by_article_ids,
    new_article_summary_with_regex_from_pb_article, update_article_content_mtime,
    update_article_summary_with_regexes, update_content_blocks, update_user_read_article,
    update_user_read_articles,
};
use crate::types::{NanoTS, Rune, now_nano_ts, time4_to_nano_ts};
use crate::utils::{backend_get, merge_url};

/// The articles that a user has read. Go's map has the others neither.
pub type UserReadArticleMap = HashMap<ArticleID, bool>;

type Lines = Slice<Slice<Option<Rune>>>;

/// Does nothing without a `content_md5`: the content is the stored one then.
pub async fn update_article_content_info(
    board_id: &BBoardID,
    article_id: &ArticleID,
    info: &ArticleContentInfo,
    update_nano_ts: NanoTS,
) -> Result<()> {
    if info.content_md5.is_empty() {
        return Ok(());
    }

    let (content_id, content_blocks) = parse_content_blocks(
        board_id,
        article_id,
        info.content.clone(),
        &info.content_md5,
        update_nano_ts,
    );
    update_content_blocks(&content_blocks, update_nano_ts).await?;

    let content_info = ArticleContentInfo {
        content_id,
        content: Slice::default(),
        content_update_nano_ts: update_nano_ts,
        ..info.clone()
    };
    schema::update_article_content_info(board_id, article_id, &content_info).await
}

/// The article and its comments.
pub fn split_parsed_content(parsed: ParsedContent<Bytes>) -> (ArticleContentInfo, Bytes) {
    let info = ArticleContentInfo {
        content_md5: parsed.content_md5,
        content: parsed.content,
        content_prefix: parsed.content_prefix,
        ip: parsed.ip,
        host: parsed.host,
        bbs: parsed.bbs,
        signature_dbcs: parsed.signature_dbcs,
        signature_md5: parsed.signature_md5,
        ..Default::default()
    };
    (info, parsed.comments_dbcs)
}

pub async fn deserialize_articles_and_update_db(
    article_summaries_b: &[Option<bbs::ArticleSummary>],
    update_nano_ts: NanoTS,
    is_bottom: bool,
) -> Result<Slice<ArticleSummaryWithRegex>> {
    if article_summaries_b.is_empty() {
        return Ok(Slice::default());
    }
    let article_summaries: Slice<_> = not_null(article_summaries_b)
        .map(|each_b| ArticleSummaryWithRegex::new(each_b, update_nano_ts, is_bottom))
        .collect();
    update_article_summary_with_regexes(&article_summaries, update_nano_ts).await?;
    Ok(article_summaries)
}

fn not_null(
    article_summaries_b: &[Option<bbs::ArticleSummary>],
) -> impl Iterator<Item = &bbs::ArticleSummary> {
    let article_summaries_b = article_summaries_b.iter();
    article_summaries_b.map(|each_b| each_b.as_ref().expect("an article is null"))
}

/// `deserializeArticlesAndUpdateDB`: also stores which of the articles the user has read.
pub async fn deserialize_user_articles_and_update_db(
    user_id: &UUserID,
    bboard_id: &BBoardID,
    article_summaries_b: &[Option<bbs::ArticleSummary>],
    update_nano_ts: NanoTS,
    is_bottom: bool,
) -> Result<(Slice<ArticleSummaryWithRegex>, UserReadArticleMap)> {
    if article_summaries_b.is_empty() {
        return Ok(Default::default());
    }

    let article_summaries =
        deserialize_articles_and_update_db(article_summaries_b, update_nano_ts, is_bottom);
    let mut article_summaries = article_summaries.await?;

    let read_articles = not_null(article_summaries_b).filter(|each_b| each_b.read);
    let read_articles = read_articles.map(|each_b| UserReadArticle {
        user_id: user_id.clone(),
        board_id: bboard_id.clone(),
        article_id: each_b.article_id.clone(),
        read_update_nano_ts: update_nano_ts,
        ..Default::default()
    });
    let mut user_read_articles: Vec<UserReadArticle> = read_articles.collect();
    let user_read_article_map = user_read_articles
        .iter()
        .map(|each| (each.article_id.clone(), true))
        .collect();

    // guest has no read state; persisting it only grows one hot index key.
    if *user_id != guest_id() {
        update_user_read_articles(&mut user_read_articles, update_nano_ts).await?;
    }

    // get n-comments
    update_article_n_comments(bboard_id, &mut article_summaries).await;

    Ok((article_summaries, user_read_article_map))
}

pub async fn deserialize_pb_articles_and_update_db(
    board_id: &BBoardID,
    article_summaries_b: &[boardd::Post],
    update_nano_ts: NanoTS,
    is_bottom: bool,
) -> Result<Slice<ArticleSummaryWithRegex>> {
    if article_summaries_b.is_empty() {
        return Ok(Slice::default());
    }
    let mut article_summaries = Vec::with_capacity(article_summaries_b.len());
    for each_b in article_summaries_b {
        let each = new_article_summary_with_regex_from_pb_article(
            board_id,
            each_b,
            update_nano_ts,
            is_bottom,
        );
        match each {
            Some(each) => article_summaries.push(each),
            None => tracing::warn!("unable to read an article of {board_id}: {each_b:?}"),
        }
    }
    update_article_summary_with_regexes(&article_summaries, update_nano_ts).await?;
    Ok(article_summaries.into())
}

/// The articles stay as they are if the numbers cannot be read.
async fn update_article_n_comments(
    bboard_id: &BBoardID,
    article_summaries: &mut [ArticleSummaryWithRegex],
) {
    let article_ids = article_summaries
        .iter()
        .map(|each| each.article_id.clone())
        .collect();
    let Ok(n_comments) = get_article_n_comments_by_article_ids(bboard_id, &article_ids).await
    else {
        return;
    };

    let n_comments = n_comments.iter().map(|each| (&each.article_id, each));
    let n_comments: HashMap<_, _> = n_comments.collect();
    for each in article_summaries {
        if let Some(found) = n_comments.get(&each.article_id) {
            each.n_comments = found.n_comments;
            each.rank = found.rank;
        }
    }
}

pub fn article_lock_key(board_id: &BBoardID, article_id: &ArticleID) -> String {
    format!("a:{board_id}:{article_id}")
}

/// What [`try_get_article_content_info`] returns.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ArticleContent {
    /// `content_id` and `content_update_nano_ts` are not always set.
    pub info: ArticleContentInfo,
    pub article_detail_summary: ArticleDetailSummary,
    /// The size of the file in go-pttbbs, or 0 if the content comes from the db.
    pub file_size: isize,
    pub hash: Fnv64_t,
}

/// 嘗試拿到 article-content
///
///  1. 根據 article-id 得到相對應的 filename, ownerid, create-time.
///  2. 嘗試從 schema 拿到 db summary 資訊. (create-time)
///  3. 如果可以從 schema 拿到 db 資訊:
///     3.1. 如果已經 deleted: return deleted.
///     3.2. 如果距離上次跟 pttbbs 拿的時間太近: 從 schema 拿到 content, return schema-content.
///  4. 嘗試做 lock.
///     4.1. 如果 lock 失敗: 從 schema 拿到 content, return schema-content.
///  5. 從 pttbbs 拿到 article
///  6. 如果從 pttbbs 拿到的時間比 schema 裡拿到的時間舊的話: return schema-content.
///  7. parse article 為 content / comments.
///  8. 將 comments parse 為 firstComments / theRestComments.
///  9. 將 theRestComments 丟進 queue 裡.
///
/// `is_system` is for cron. `is_hash` always asks go-pttbbs, and fails if someone else holds the
/// lock. Both process the comments before they return, instead of in the queue.
pub async fn try_get_article_content_info(
    user_id: &UUserID,
    bboard_id: &BBoardID,
    article_id: &ArticleID,
    c: &Context,
    is_system: bool,
    is_hash: bool,
    is_content: bool,
) -> ApiResult<ArticleContent> {
    let request = ContentRequest {
        user_id,
        bboard_id,
        article_id,
        c,
        is_system,
        is_hash,
        is_content,
    };
    let (article_content, read_nano_ts) = request.get().await?;
    if !is_system {
        let content = &article_content.info.content;
        set_user_read_article(content, user_id, bboard_id, article_id, read_nano_ts).await;
    }
    Ok(article_content)
}

struct ContentRequest<'a> {
    user_id: &'a UUserID,
    bboard_id: &'a BBoardID,
    article_id: &'a ArticleID,
    c: &'a Context,
    is_system: bool,
    is_hash: bool,
    is_content: bool,
}

impl ContentRequest<'_> {
    /// The second value is when the user has read the article. Go leaves it at 0 when the content
    /// is still that of the db.
    async fn get(&self) -> ApiResult<(ArticleContent, NanoTS)> {
        let (bboard_id, article_id) = (self.bboard_id, self.article_id);

        // get article-info (ensuring valid article-id)
        let article_create_time = article_id.to_raw().create_time().or_fail(500)?;
        let article_create_nano_ts = time4_to_nano_ts(article_create_time);

        // get from backend with content-mtime
        // estimated max 500ms + 3 seconds
        let mut article_detail_summary = try_get_article_detail_summary(
            self.user_id,
            bboard_id,
            article_id,
            article_create_time,
            self.c,
            self.is_system,
        )
        .await?;

        // preliminarily checking article-detail-summary.
        if article_detail_summary.is_deleted {
            return Err(Failure::new(404, ERR_ALREADY_DELETED));
        }
        if article_detail_summary.create_time == NanoTS(0) {
            article_detail_summary.create_time = article_create_nano_ts;
        }

        // already got the most updated content.
        if !self.is_hash && is_too_soon(article_detail_summary.content_update_nano_ts) {
            let article_content = self.stored(article_detail_summary).await?;
            return Ok((article_content, NanoTS(0)));
        }

        // 4. do lock. if failed, return the data in db.
        match ArticleLock::take(article_lock_key(bboard_id, article_id)).await {
            Ok(lock) => {
                let fetch = self.fetch(article_detail_summary, article_create_nano_ts);
                lock.hold_during(fetch).await
            }
            Err(e) if self.is_hash => Err(Failure::new(500, e)),
            Err(_) => {
                let article_content = self.stored(article_detail_summary).await?;
                Ok((article_content, now_nano_ts()))
            }
        }
    }

    async fn stored_info(&self) -> ApiResult<ArticleContentInfo> {
        let info = get_article_content_info(self.bboard_id, self.article_id, self.is_content);
        let info = info.await.or_fail(500)?;
        Ok(info.expect("the article is not in the db"))
    }

    async fn stored(
        &self,
        article_detail_summary: ArticleDetailSummary,
    ) -> ApiResult<ArticleContent> {
        Ok(ArticleContent {
            info: self.stored_info().await?,
            article_detail_summary,
            ..Default::default()
        })
    }

    /// Steps 5 to 9, with the lock.
    async fn fetch(
        &self,
        article_detail_summary: ArticleDetailSummary,
        article_create_time: NanoTS,
    ) -> ApiResult<(ArticleContent, NanoTS)> {
        let (bboard_id, article_id) = (self.bboard_id, self.article_id);

        // 5. get article from pttbbs
        let params = GetArticleParams {
            retrieve_ts: article_detail_summary.content_mtime.to_time4(),
            is_system: self.is_system,
            is_hash: self.is_hash,
        };
        let url_map = HashMap::from([("bid", bboard_id.0.clone()), ("aid", article_id.0.clone())]);
        let url = merge_url(&url_map, GET_ARTICLE_R);
        let result_b = backend_get(self.c.request(), &url, &params, BTreeMap::new()).await;
        let result_b: GetArticleResult = result_b.or_fail_with_status()?;

        let mut article_content = ArticleContent {
            info: ArticleContentInfo::default(),
            article_detail_summary,
            file_size: result_b.content.len() as isize,
            hash: result_b.hash,
        };

        // 6. check content-mtime (no modify from backend, no need to parse again)
        let content_mtime = time4_to_nano_ts(result_b.mtime);
        let detail = &mut article_content.article_detail_summary;
        if detail.content_mtime >= content_mtime {
            article_content.info = self.stored_info().await?;
            return Ok((article_content, NanoTS(0)));
        }

        // XXX possibly the article is deleted. Need to check error-code and mark the article as
        // deleted.
        if result_b.content.is_nil() {
            return Err(Failure::new(500, ERR_NO_ARTICLE));
        }

        // 7. parse article as content / commentsDBCS
        let update_nano_ts = now_nano_ts();
        let parsed = parse_content(&result_b.content, &detail.content_md5);
        let (mut info, comments_dbcs) = split_parsed_content(parsed);

        // update article
        // we need update-article-content be the 1st to upload,
        // because it's possible that there is no first-comments.
        // only article-content is guaranteed.
        update_article_content_info(bboard_id, article_id, &info, update_nano_ts)
            .await
            .or_fail(500)?;
        if info.content_md5.is_empty() {
            info = self.stored_info().await?;
        }
        article_content.info = info;

        let comments = CommentQueue {
            bboard_id: bboard_id.clone(),
            article_id: article_id.clone(),
            owner_id: detail.owner.clone(),
            comment_dbcs: comments_dbcs,
            article_create_time,
            article_mtime: content_mtime,
            update_nano_ts,
        };
        if self.is_system || self.is_hash {
            let _ = process_comment_queue(&comments).await;
        } else if store_first_comments(comments, detail).await.is_err() {
            // if failed update: we still send the content back.
            // (no updating the content-mtime in db,
            // so the data will be re-processed again next time).
            return Ok((article_content, update_nano_ts));
        }

        // everything is good, update content-mtime
        let _ = update_article_content_mtime(bboard_id, article_id, content_mtime).await;

        Ok((article_content, update_nano_ts))
    }
}

/// Stores the first comments and queues all of them.
async fn store_first_comments(
    comments: CommentQueue,
    article_detail_summary: &mut ArticleDetailSummary,
) -> Result<()> {
    // 8. parse comments as firstComments and theRestComments
    let FirstComments {
        first_comments,
        first_comments_md5,
        ..
    } = parse_first_comments(
        &comments.bboard_id,
        &comments.article_id,
        &comments.owner_id,
        comments.article_create_time,
        comments.article_mtime,
        &comments.comment_dbcs,
        &article_detail_summary.first_comments_md5,
    )
    .await?;

    // update first-comments
    // possibly err because the data is too old.
    // we don't need to queue and update content-mtime if the data is too old.
    try_update_first_comments(
        &first_comments,
        &first_comments_md5,
        comments.update_nano_ts,
        article_detail_summary,
    )
    .await?;

    // 9. enqueue and n_comments
    queue_comment_dbcs(comments)?;

    if article_detail_summary.n_comments == 0 {
        article_detail_summary.n_comments = first_comments.len() as isize;
    }
    Ok(())
}

fn is_too_soon(update_nano_ts: NanoTS) -> bool {
    let age = now_nano_ts().0.wrapping_sub(update_nano_ts.0);
    age < GET_ARTICLE_CONTENT_INFO_TOO_SOON_NANO_TS.0
}

/// Asks go-pttbbs for an article that is not in the db.
async fn try_get_article_detail_summary(
    user_id: &UUserID,
    board_id: &BBoardID,
    article_id: &ArticleID,
    article_create_time: Time4,
    c: &Context,
    is_system: bool,
) -> ApiResult<ArticleDetailSummary> {
    let stored = get_article_detail_summary(board_id, article_id).await;
    if let Some(article_detail_summary) = stored.or_fail(500)? {
        return Ok(article_detail_summary);
    }

    // backend load-general-articles
    let params = LoadGeneralArticlesParams {
        start_idx: serialize_article_idx_str(&bbs::ArticleSummary {
            article_id: article_id.clone(),
            create_time: article_create_time,
            ..Default::default()
        }),
        n_articles: 1,
        desc: false,
        is_system,
    };
    let url_map = HashMap::from([("bid", board_id.0.clone())]);
    let url = merge_url(&url_map, LOAD_GENERAL_ARTICLES_R);
    let result_b = backend_get(c.request(), &url, &params, BTreeMap::new()).await;
    let result_b: LoadGeneralArticlesResult = result_b.or_fail_with_status()?;
    let Some(article_b) = result_b.articles.first() else {
        return Err(Failure::new(500, ERR_NO_ARTICLE));
    };
    let article_b = article_b.as_ref().expect("the article is null");
    if article_b.article_id != *article_id {
        return Err(Failure::new(500, ERR_NO_ARTICLE));
    }

    // update to db
    let articles = deserialize_user_articles_and_update_db(
        user_id,
        board_id,
        &result_b.articles,
        now_nano_ts(),
        false,
    );
    let (articles, _) = articles.await.or_fail(500)?;
    let article = articles[0].clone();

    Ok(ArticleDetailSummary {
        bboard_id: board_id.clone(),
        article_id: article_id.clone(),
        create_time: article.create_time,
        mtime: article.mtime,
        recommend: article.recommend,
        owner: article.owner,
        title: article.title,
        money: article.money,
        class: article.class,
        filemode: article.filemode,
        update_nano_ts: article.update_nano_ts,
        subject_type: article.subject_type,
        ..Default::default()
    })
}

/// Does nothing if the article has no content.
pub async fn set_user_read_article(
    content: &Lines,
    user_id: &UUserID,
    board_id: &BBoardID,
    article_id: &ArticleID,
    update_nano_ts: NanoTS,
) {
    // guest has no read state; persisting it only grows one hot index key.
    if content.is_nil() || *user_id == guest_id() {
        return;
    }

    let mut user_read_article = UserReadArticle {
        user_id: user_id.clone(),
        board_id: board_id.clone(),
        article_id: article_id.clone(),
        read_update_nano_ts: update_nano_ts,
        ..Default::default()
    };
    let _ = update_user_read_article(&mut user_read_article).await;
}

/// The current content from go-pttbbs, with the size and the hash that an edit needs.
pub async fn edit_article_get_article_content_info(
    user_id: &UUserID,
    board_id: &BBoardID,
    article_id: &ArticleID,
    c: &Context,
    is_content: bool,
) -> ApiResult<ArticleContent> {
    try_get_article_content_info(user_id, board_id, article_id, c, false, true, is_content).await
}

/// Joins the neighbours with the same colors in every line.
pub fn simplify_content(content: Lines) -> Lines {
    content.into_iter().map(simplify_each_runes).collect()
}

pub(super) fn simplify_each_runes(runes: Slice<Option<Rune>>) -> Slice<Option<Rune>> {
    if runes.len() <= 1 {
        return runes;
    }

    let mut simplified: Vec<Rune> = Vec::with_capacity(runes.len());
    for each in runes {
        let each = each.expect("a rune is null");
        match simplified.last_mut() {
            Some(pre) if pre.color0 == each.color0 && pre.color1 == each.color1 => {
                pre.utf8 += &each.utf8;
                pre.big5.extend_from_slice(&each.big5);
                pre.dbcs.extend_from_slice(&each.dbcs);
                pre.dbcs_str += &each.dbcs_str;
            }
            _ => simplified.push(each),
        }
    }
    simplified.into_iter().map(Some).collect()
}
