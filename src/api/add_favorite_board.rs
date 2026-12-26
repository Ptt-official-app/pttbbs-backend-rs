use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, ERR_INVALID_USER, Failure, OrFail, UserInfo, get_root_fav,
    locate_level, login_required_path_json, post_add_favorite, to_readable_board_id,
};
use crate::apitypes::{BoardSummary, FBoardID};
use crate::go_struct;
use crate::pttbbs::bbs::UUserID;
use crate::schema::LevelIdx;

pub const ADD_FAVORITE_BOARD_R: &str = "/user/:user_id/favorites/addboard";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct AddFavoriteBoardParams {
        pub level_idx: LevelIdx => LevelIdx json:"level_idx,omitempty" form:"level_idx,omitempty" url:"level_idx,omitempty";
        pub fboard_id: FBoardID => FBoardID json:"bid" form:"bid" url:"bid";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct AddFavoriteBoardPath {
        pub user_id: UUserID => UserID uri:"user_id";
    }
}

pub type AddFavoriteResult = Option<BoardSummary>;

pub async fn add_favorite_board_wrapper(request: ApiRequest) -> Response {
    let (params, path) = Default::default();
    login_required_path_json(add_favorite_board, params, path, request).await
}

pub async fn add_favorite_board(
    _remote_addr: &str,
    user: &UserInfo,
    params: &AddFavoriteBoardParams,
    path: &AddFavoriteBoardPath,
    c: &Context,
) -> ApiResult<AddFavoriteResult> {
    let user_id = &user.user_id;
    if *user_id != path.user_id {
        return Err(Failure::new(403, ERR_INVALID_USER));
    }

    let board_id = to_readable_board_id(user, &params.fboard_id).await?;
    let (bid, _) = board_id.to_raw().or_fail(500)?;

    let level_idx = &params.level_idx;
    let mut root_fav = get_root_fav(user_id, c).await?;
    let mut the_fav = locate_level(&mut root_fav, level_idx).or_fail(500)?;
    let idx = the_fav.add_board(bid).or_fail(500)?;

    post_add_favorite(user_id, &root_fav, level_idx, idx, c, true).await
}
