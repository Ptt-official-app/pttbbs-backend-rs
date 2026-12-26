use std::collections::{BTreeMap, HashMap};

use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, ERR_INVALID_PARAMS, Failure, OrFail, OrFailWithStatus,
    UserInfo, board_id_err_to_status_code, deserialize_user_articles_and_update_db,
    login_required_path_json, set_user_read_article, to_board_id, try_update_comments,
};
use crate::apitypes::{self, FArticleID, FBoardID};
use crate::dbcs::parse_comments;
use crate::go_struct;
use crate::gocompat::Slice;
use crate::pttbbs::api as pttbbsapi;
use crate::pttbbs::bbs::UUserID;
use crate::types::{now_nano_ts, time4_to_nano_ts};
use crate::utils::{backend_post, merge_url};

pub const CROSS_POST_R: &str = "/board/:bid/article/:aid/crosspost";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct CrossPostParams {
        pub x_board_id: FBoardID => XBoardID json:"xbid" form:"xbid" url:"xbid";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct CrossPostPath {
        pub fboard_id: FBoardID => FBoardID uri:"bid" binding:"required";
        pub farticle_id: FArticleID => FArticleID uri:"aid" binding:"required";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct CrossPostResult {
        pub article: Option<apitypes::ArticleSummary> => Article json:"article";
        pub comment: Option<apitypes::Comment> => Comment json:"comment";

        pub token_user: UUserID => TokenUser json:"tokenuser";
    }
}

pub async fn cross_post_wrapper(request: ApiRequest) -> Response {
    let (params, path) = Default::default();
    login_required_path_json(cross_post, params, path, request).await
}

pub async fn cross_post(
    _remote_addr: &str,
    user: &UserInfo,
    params: &CrossPostParams,
    path: &CrossPostPath,
    c: &Context,
) -> ApiResult<CrossPostResult> {
    let user_id = &user.user_id;
    let board_id = to_board_id(&path.fboard_id).await;
    let board_id = board_id.map_err(|e| Failure::new(board_id_err_to_status_code(&e), e))?;
    let x_board_id = to_board_id(&params.x_board_id).await;
    let x_board_id = x_board_id.map_err(|e| Failure::new(board_id_err_to_status_code(&e), e))?;
    let article_id = path.farticle_id.to_article_id();

    // backend
    let params_b = pttbbsapi::CrossPostParams {
        x_board_id: x_board_id.clone(),
    };
    let url_map = HashMap::from([("bid", board_id.0.clone()), ("aid", article_id.0.clone())]);
    let url = merge_url(&url_map, pttbbsapi::CROSS_POST_R);
    let result_b = backend_post(c.request(), &url, &params_b, BTreeMap::new()).await;
    let result_b: pttbbsapi::CrossPostResult = result_b.or_fail_with_status()?;

    // set article
    let the_list_b = [result_b.article_summary];
    let update_nano_ts = now_nano_ts();
    let articles = deserialize_user_articles_and_update_db(
        user_id,
        &x_board_id,
        &the_list_b,
        update_nano_ts,
        false,
    );
    let (article_summaries_db, _) = articles.await.or_fail(500)?;
    let article_summary_db = &article_summaries_db[0];

    let dummy_content = Slice::from(Vec::new());
    set_user_read_article(
        &dummy_content,
        user_id,
        &board_id,
        &article_summary_db.article_id,
        update_nano_ts,
    )
    .await;

    let article_summary =
        apitypes::ArticleSummary::from_with_regex(article_summary_db, &UUserID::default());

    // comment
    let mut db_comments = parse_comments(user_id, &result_b.comment, &result_b.comment);
    let db_comment = db_comments.first_mut();
    let db_comment = db_comment.ok_or(Failure::new(500, ERR_INVALID_PARAMS))?;
    db_comment.create_time = time4_to_nano_ts(result_b.comment_mtime);
    db_comment.bboard_id = board_id;
    db_comment.article_id = article_id;
    db_comment.set_sort_time(update_nano_ts);
    try_update_comments(&db_comments, update_nano_ts)
        .await
        .or_fail(500)?;

    let comment = apitypes::Comment::new(&db_comments[0], &UUserID::default());
    Ok(CrossPostResult {
        article: Some(article_summary),
        comment: Some(comment),
        token_user: user_id.clone(),
    })
}
