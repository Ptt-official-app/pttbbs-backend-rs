use std::collections::{BTreeMap, HashMap};

use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, ERR_INVALID_PARAMS, Failure, OrFail, OrFailWithStatus,
    UserInfo, board_id_err_to_status_code, check_user_board_perm_postable,
    login_required_path_json, to_board_id, try_update_comments,
};
use crate::apitypes::{self, FArticleID, FBoardID};
use crate::dbcs::parse_comments;
use crate::go_struct;
use crate::pttbbs::api as pttbbsapi;
use crate::pttbbs::ptttype::CommentType;
use crate::types::{now_nano_ts, time4_to_nano_ts, utf8_to_big5};
use crate::utils::{backend_post, merge_url};

pub const CREATE_COMMENT_R: &str = "/board/:bid/article/:aid/comment";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct CreateCommentParams {
        pub comment_type: CommentType => CommentType json:"type" form:"type" url:"type";
        pub content: String => Content json:"content" form:"content" url:"content";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct CreateCommentPath {
        pub fboard_id: FBoardID => FBoardID uri:"bid" binding:"required";
        pub farticle_id: FArticleID => FArticleID uri:"aid" binding:"required";
    }
}

pub type CreateCommentResult = apitypes::Comment;

pub async fn create_comment_wrapper(request: ApiRequest) -> Response {
    let (params, path) = Default::default();
    login_required_path_json(create_comment, params, path, request).await
}

pub async fn create_comment(
    _remote_addr: &str,
    user: &UserInfo,
    params: &CreateCommentParams,
    path: &CreateCommentPath,
    c: &Context,
) -> ApiResult<CreateCommentResult> {
    let user_id = &user.user_id;
    let board_id = to_board_id(&path.fboard_id).await;
    let board_id = board_id.map_err(|e| Failure::new(board_id_err_to_status_code(&e), e))?;
    let article_id = path.farticle_id.to_article_id();
    check_user_board_perm_postable(user, &board_id)
        .await
        .or_fail(403)?;

    // backend
    let params_b = pttbbsapi::CreateCommentParams {
        comment_type: params.comment_type,
        content: utf8_to_big5(&params.content),
    };
    let url_map = HashMap::from([("bid", board_id.0.clone()), ("aid", article_id.0.clone())]);
    let url = merge_url(&url_map, pttbbsapi::CREATE_COMMENT_R);
    let result_b = backend_post(c.request(), &url, &params_b, BTreeMap::new()).await;
    let result_b: pttbbsapi::CreateCommentResult = result_b.or_fail_with_status()?;

    let mut db_comments = parse_comments(user_id, &result_b.content, &result_b.content);
    let db_comment = db_comments.first_mut();
    let db_comment = db_comment.ok_or(Failure::new(500, ERR_INVALID_PARAMS))?;
    db_comment.create_time = time4_to_nano_ts(result_b.mtime);
    db_comment.bboard_id = board_id;
    db_comment.article_id = article_id;
    let update_nano_ts = now_nano_ts();
    db_comment.set_sort_time(update_nano_ts);
    try_update_comments(&db_comments, update_nano_ts)
        .await
        .or_fail(500)?;

    Ok(CreateCommentResult::new(&db_comments[0], user_id))
}
