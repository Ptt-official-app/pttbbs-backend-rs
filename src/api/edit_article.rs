use std::collections::{BTreeMap, HashMap};

use axum::response::Response;

use super::comment_utils::{comment_dbcss_to_comments_dbcs, lines};
use super::{
    ApiRequest, ApiResult, ArticleLock, Context, Failure, OrFail, OrFailWithStatus, UserInfo,
    article_lock_key, board_id_err_to_status_code, check_user_article_perm_editable,
    edit_article_get_article_content_info, login_required_path_json, split_parsed_content,
    to_board_id, update_article_content_info,
};
use crate::apitypes::{FArticleID, FBoardID};
use crate::dbcs::{parse_content, utf8_to_dbcs};
use crate::go_struct;
use crate::gocompat::Bytes;
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::api as pttbbsapi;
use crate::pttbbs::bbs::{ArticleID, BBoardID, UUserID};
use crate::schema::{
    ArticleEditSummary, get_all_comment_dbcss, update_article_content_mtime,
    update_article_edit_summary,
};
use crate::types::{Rune, Time8, now_nano_ts, time4_to_nano_ts, utf8_to_big5};
use crate::utils::{backend_post, merge_url};

pub const EDIT_ARTICLE_R: &str = "/board/:bid/article/:aid/edit";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct EditArticleParams {
        pub post_type: String => PostType json:"class" form:"class" url:"class";
        pub title: String => Title json:"title" form:"title" url:"title";
        pub content: Slice<Slice<Option<Rune>>> => Content
            json:"content" form:"content" url:"content";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct EditArticlePath {
        pub fboard_id: FBoardID => FBoardID uri:"bid";
        pub farticle_id: FArticleID => FArticleID uri:"aid";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct EditArticleResult {
        pub mtime: Time8 => MTime json:"modified";
        pub content: Slice<Slice<Option<Rune>>> => Content json:"content";
        pub content_prefix: Slice<Slice<Option<Rune>>> => ContentPrefix json:"prefix";
        pub title: String => Title json:"title";
        /// can be: R: 轉, \[class\]
        pub class: String => Class json:"class";
        pub token_user: UUserID => TokenUser json:"tokenuser";
    }
}

pub async fn edit_article_detail_wrapper(request: ApiRequest) -> Response {
    let (params, path) = Default::default();
    login_required_path_json(edit_article_detail, params, path, request).await
}

pub async fn edit_article_detail(
    _remote_addr: &str,
    user: &UserInfo,
    params: &EditArticleParams,
    path: &EditArticlePath,
    c: &Context,
) -> ApiResult<EditArticleResult> {
    let user_id = &user.user_id;
    let board_id = to_board_id(&path.fboard_id).await;
    let board_id = board_id.map_err(|e| Failure::new(board_id_err_to_status_code(&e), e))?;
    let article_id = path.farticle_id.to_article_id();

    // check permission
    check_user_article_perm_editable(user, &board_id, &article_id, true)
        .await
        .or_fail(403)?;

    let old = edit_article_get_article_content_info(user_id, &board_id, &article_id, c, false);
    let mut old = old.await?;

    let mut content = params.content.clone();
    let all_content_dbcs = edit_article_compile_content(
        &board_id,
        &article_id,
        &mut content,
        &mut old.info.content_prefix,
        &old.info.signature_dbcs,
    );
    let all_content_dbcs = all_content_dbcs.await.or_fail(500)?;

    let (the_type, the_title) = if params.title.is_empty() {
        Default::default()
    } else {
        (utf8_to_big5(&params.post_type), utf8_to_big5(&params.title))
    };
    let params_b = pttbbsapi::EditArticleParams {
        old_sz: old.file_size,
        old_sum: old.hash,
        post_type: the_type,
        title: the_title,
        content: all_content_dbcs,
    };

    // 4. do lock. if failed, return the data in db.
    let lock = ArticleLock::take(article_lock_key(&board_id, &article_id)).await;
    let edit = write_article(&board_id, &article_id, &params_b, c);
    let article_edit_summary = lock.or_fail(500)?.hold_during(edit).await?;

    Ok(EditArticleResult {
        mtime: article_edit_summary.mtime.to_time8(),
        content,
        title: article_edit_summary.title,
        class: article_edit_summary.class,
        token_user: user_id.clone(),
        ..Default::default()
    })
}

/// Sends the article to go-pttbbs, and stores what it answers. The caller holds the lock.
async fn write_article(
    board_id: &BBoardID,
    article_id: &ArticleID,
    params_b: &pttbbsapi::EditArticleParams,
    c: &Context,
) -> ApiResult<ArticleEditSummary> {
    let url_map = HashMap::from([("bid", board_id.0.clone()), ("aid", article_id.0.clone())]);
    let url = merge_url(&url_map, pttbbsapi::EDIT_ARTICLE_R);
    let result_b = backend_post(c.request(), &url, params_b, BTreeMap::new()).await;
    let result_b: pttbbsapi::EditArticleResult = result_b.or_fail_with_status()?;

    let update_nano_ts = now_nano_ts();
    let (info, _) = split_parsed_content(parse_content(&result_b.content, ""));

    // update article
    // we need update-article-content be the 1st to upload,
    // because it's possible that there is no first-comments.
    // only article-content is guaranteed.
    update_article_content_info(board_id, article_id, &info, update_nano_ts)
        .await
        .or_fail(500)?;

    let content_mtime = time4_to_nano_ts(result_b.mtime);
    let _ = update_article_content_mtime(board_id, article_id, content_mtime).await;

    // update article-edit-summary
    let article_edit_summary = ArticleEditSummary::new(
        content_mtime,
        &result_b.real_title,
        &result_b.full_title,
        &result_b.class,
        update_nano_ts,
    );
    update_article_edit_summary(board_id, article_id, &article_edit_summary, update_nano_ts)
        .await
        .or_fail(500)?;
    Ok(article_edit_summary)
}

/// The lines of the whole article in DBCS. This also sets the DBCS of the runes.
pub async fn edit_article_compile_content(
    board_id: &BBoardID,
    article_id: &ArticleID,
    content: &mut [Slice<Option<Rune>>],
    prefix: &mut [Slice<Option<Rune>>],
    signature_dbcs: &Bytes,
) -> Result<Slice<Bytes>> {
    let comment_dbcss = get_all_comment_dbcss(board_id, article_id).await?;

    let mut all_content_dbcs = Vec::new();
    all_content_dbcs.extend(utf8_to_dbcs(prefix));
    all_content_dbcs.extend(utf8_to_dbcs(content));
    all_content_dbcs.extend(lines(signature_dbcs));
    all_content_dbcs.extend(comment_dbcss_to_comments_dbcs(&comment_dbcss));
    Ok(all_content_dbcs.into())
}
