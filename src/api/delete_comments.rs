use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, ERR_INVALID_PARAMS, Failure, OrFail, UserInfo,
    board_id_err_to_status_code, check_user_article_perm_editable,
    edit_article_get_article_content_info, login_required_path_json, post_update_comments,
    to_board_id,
};
use crate::apitypes::{DeleteCommentParams, FArticleID, FBoardID};
use crate::go_struct;
use crate::gocompat::Slice;
use crate::pttbbs::bbs::{ArticleID, BBoardID, UUserID};
use crate::schema::{Comment, get_comment_map_by_comment_ids, update_comments};
use crate::types::now_nano_ts;

pub const DELETE_COMMENTS_R: &str = "/board/:bid/article/:aid/deletecomments";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct DeleteCommentsParams {
        pub the_list: Slice<Option<DeleteCommentParams>> => TheList
            json:"list" form:"list" url:"list";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct DeleteCommentsPath {
        pub fboard_id: FBoardID => FBoardID uri:"bid";
        pub farticle_id: FArticleID => FArticleID uri:"aid";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct DeleteCommentsResult {
        pub success: bool => Success json:"success";
        pub token_user: UUserID => TokenUser json:"tokenuser";
    }
}

pub async fn delete_comments_wrapper(request: ApiRequest) -> Response {
    let (params, path) = Default::default();
    login_required_path_json(delete_comments, params, path, request).await
}

pub async fn delete_comments(
    remote_addr: &str,
    user: &UserInfo,
    params: &DeleteCommentsParams,
    path: &DeleteCommentsPath,
    c: &Context,
) -> ApiResult<DeleteCommentsResult> {
    let user_id = &user.user_id;
    let board_id = to_board_id(&path.fboard_id).await;
    let board_id = board_id.map_err(|e| Failure::new(board_id_err_to_status_code(&e), e))?;
    let article_id = path.farticle_id.to_article_id();

    // comments are written back through go-pttbbs edit-article, which only allows the article owner (or SYSOP).
    // check it before touching the db.
    check_user_article_perm_editable(user, &board_id, &article_id, true)
        .await
        .or_fail(403)?;

    let old = edit_article_get_article_content_info(user_id, &board_id, &article_id, c, true);
    let mut old = old.await?;

    let deletes = &params.the_list;
    delete_comments_update_comments(user_id, remote_addr, &board_id, &article_id, deletes).await?;

    post_update_comments(&board_id, &article_id, &mut old, c).await?;
    Ok(DeleteCommentsResult {
        success: true,
        token_user: user_id.clone(),
    })
}

/// Writes nothing if one of the comments does not exist.
async fn delete_comments_update_comments(
    user_id: &UUserID,
    remote_addr: &str,
    board_id: &BBoardID,
    article_id: &ArticleID,
    deletes: &[Option<DeleteCommentParams>],
) -> ApiResult<()> {
    let deletes = deletes.iter();
    let deletes: Vec<_> = deletes
        .map(|each| each.as_ref().expect("a comment to delete is null"))
        .collect();
    let comment_ids = deletes.iter().map(|each| each.comment_id.clone()).collect();

    let update_nano_ts = now_nano_ts();
    let comment_map = get_comment_map_by_comment_ids(board_id, article_id, &comment_ids);
    let mut comment_map = comment_map.await.or_fail(500)?;

    for each in &deletes {
        let comment = comment_map.get(&each.comment_id).cloned();
        let comment = comment.ok_or(Failure::new(400, ERR_INVALID_PARAMS))?;
        let new_comment = each.to_comment(comment, user_id, remote_addr, update_nano_ts);
        comment_map.insert(each.comment_id.clone(), new_comment);
    }
    // Only now, because the last reason counts for a comment that is in the list twice.
    let comments = deletes.iter();
    let comments = comments.filter_map(|each| comment_map.get(&each.comment_id));
    let comments: Vec<Comment> = comments.cloned().collect();

    update_comments(&comments, update_nano_ts)
        .await
        .or_fail(500)
}
