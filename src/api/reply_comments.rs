use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, ERR_INVALID_PARAMS, Failure, OrFail, UserInfo,
    board_id_err_to_status_code, check_user_article_perm_editable,
    edit_article_get_article_content_info, login_required_path_json, post_update_comments,
    to_board_id,
};
use crate::apitypes::{FArticleID, FBoardID, ReplyCommentParams};
use crate::go_struct;
use crate::gocompat::Slice;
use crate::pttbbs::bbs::{ArticleID, BBoardID, UUserID};
use crate::schema::{get_comment_sort_time_map_by_comment_ids, update_comments};
use crate::types::now_nano_ts;

pub const REPLY_COMMENTS_R: &str = "/board/:bid/article/:aid/replycomments";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct ReplyCommentsParams {
        pub the_list: Slice<Option<ReplyCommentParams>> => TheList
            json:"list" form:"list" url:"list";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct ReplyCommentsPath {
        pub fboard_id: FBoardID => FBoardID uri:"bid";
        pub farticle_id: FArticleID => FArticleID uri:"aid";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct ReplyCommentsResult {
        pub success: bool => Success json:"success";

        pub token_user: UUserID => TokenUser json:"tokenuser";
    }
}

pub async fn reply_comments_wrapper(request: ApiRequest) -> Response {
    let (params, path) = Default::default();
    login_required_path_json(reply_comments, params, path, request).await
}

pub async fn reply_comments(
    remote_addr: &str,
    user: &UserInfo,
    params: &ReplyCommentsParams,
    path: &ReplyCommentsPath,
    c: &Context,
) -> ApiResult<ReplyCommentsResult> {
    let user_id = &user.user_id;
    let board_id = to_board_id(&path.fboard_id).await;
    let board_id = board_id.map_err(|e| Failure::new(board_id_err_to_status_code(&e), e))?;
    let article_id = path.farticle_id.to_article_id();

    // check permission
    // comments are written back through go-pttbbs edit-article, which only allows the article owner (or SYSOP).
    check_user_article_perm_editable(user, &board_id, &article_id, true)
        .await
        .or_fail(403)?;

    let old = edit_article_get_article_content_info(user_id, &board_id, &article_id, c, true);
    let mut old = old.await?;

    let replies = &params.the_list;
    reply_comments_update_replies(user_id, remote_addr, &board_id, &article_id, replies).await?;

    post_update_comments(&board_id, &article_id, &mut old, c).await?;
    Ok(ReplyCommentsResult {
        success: true,

        token_user: user_id.clone(),
    })
}

/// Writes nothing if one of the comments does not exist.
async fn reply_comments_update_replies(
    user_id: &UUserID,
    remote_addr: &str,
    board_id: &BBoardID,
    article_id: &ArticleID,
    replies: &[Option<ReplyCommentParams>],
) -> ApiResult<()> {
    let update_nano_ts = now_nano_ts();
    let replies = replies.iter();
    let replies: Vec<_> = replies
        .map(|each| each.as_ref().expect("a reply is null"))
        .collect();
    let comment_ids = replies.iter().map(|each| each.comment_id.clone()).collect();
    let sort_time_map =
        get_comment_sort_time_map_by_comment_ids(board_id, article_id, &comment_ids);
    let sort_time_map = sort_time_map.await.or_fail(500)?;

    let mut reply_comments = Vec::with_capacity(replies.len());
    for each in replies {
        let sort_time = sort_time_map.get(&each.comment_id);
        let sort_time = sort_time.ok_or(Failure::new(400, ERR_INVALID_PARAMS))?;
        reply_comments.push(each.clone().to_comment(
            user_id,
            remote_addr,
            board_id,
            article_id,
            *sort_time,
            update_nano_ts,
        ));
    }

    update_comments(&reply_comments, update_nano_ts)
        .await
        .or_fail(500)
}
