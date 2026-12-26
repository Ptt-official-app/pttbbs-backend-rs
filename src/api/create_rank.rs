use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, ERR_INVALID_PARAMS, ERR_INVALID_USER, ERR_NO_ARTICLE, Failure,
    OrFail, UserInfo, board_id_err_to_status_code, check_user_board_perm_readable,
    login_required_path_json, to_board_id,
};
use crate::apitypes::{FArticleID, FBoardID};
use crate::go_struct;
use crate::pttbbs::bbs::UUserID;
use crate::schema::{get_article_summary, update_article_rank, update_rank};
use crate::types::now_nano_ts;

pub const CREATE_RANK_R: &str = "/board/:bid/article/:aid/rank";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct CreateRankParams {
        pub rank: isize => Rank json:"rank" form:"rank" url:"rank";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct CreateRankPath {
        pub fboard_id: FBoardID => FBoardID uri:"bid" binding:"required";
        pub farticle_id: FArticleID => FArticleID uri:"aid" binding:"required";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct CreateRankResult {
        pub rank: isize => Rank json:"rank";

        pub token_user: UUserID => TokenUser json:"tokenuser";
    }
}

pub async fn create_rank_wrapper(request: ApiRequest) -> Response {
    let (params, path) = Default::default();
    login_required_path_json(create_rank, params, path, request).await
}

pub async fn create_rank(
    _remote_addr: &str,
    user: &UserInfo,
    params: &CreateRankParams,
    path: &CreateRankPath,
    _c: &Context,
) -> ApiResult<CreateRankResult> {
    // rank is -1 (dislike), 0 (cancel) or 1 (like).
    if !(-1..=1).contains(&params.rank) {
        return Err(Failure::new(400, ERR_INVALID_PARAMS));
    }

    let user_id = &user.user_id;
    // all the guests share the same guest-record, so ranking requires login.
    if user.is_guest() {
        return Err(Failure::new(403, ERR_INVALID_USER));
    }

    let board_id = to_board_id(&path.fboard_id).await;
    let board_id = board_id.map_err(|e| Failure::new(board_id_err_to_status_code(&e), e))?;
    let article_id = path.farticle_id.to_article_id();

    // check permission
    let article_summary = get_article_summary(&board_id, &article_id).await;
    let article_summary = article_summary.or_fail(500)?;
    let article_summary = article_summary.ok_or(Failure::new(400, ERR_NO_ARTICLE))?;
    if article_summary.owner == *user_id {
        return Err(Failure::new(403, ERR_INVALID_USER));
    }
    check_user_board_perm_readable(user, &board_id)
        .await
        .or_fail(403)?;

    // update rank
    let update_nano_ts = now_nano_ts();
    let orig_rank = update_rank(&board_id, &article_id, user_id, params.rank, update_nano_ts);
    let orig_rank = orig_rank.await.or_fail(500)?;
    let diff_rank = params.rank.wrapping_sub(orig_rank);
    let new_rank = update_article_rank(&board_id, &article_id, diff_rank, update_nano_ts);
    let new_rank = new_rank.await.or_fail(500)?;

    Ok(CreateRankResult {
        rank: new_rank,
        token_user: user_id.clone(),
    })
}
