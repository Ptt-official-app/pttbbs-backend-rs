use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, ERR_INVALID_USER, Failure, OrFail, UserInfo, get_root_fav,
    locate_level, login_required_path_json, try_get_user_favorites, try_write_fav,
};
use crate::go_struct;
use crate::gocompat::error::Error;
use crate::gocompat::strconv::atoi;
use crate::pttbbs::bbs::UUserID;
use crate::schema::LevelIdx;

pub const DELETE_FAVORITE_R: &str = "/user/:user_id/favorites/delete";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct DeleteFavoriteParams {
        pub level_idx: LevelIdx => LevelIdx json:"level_idx,omitempty" form:"level_idx,omitempty" url:"level_idx,omitempty";
        pub idx: String => Idx json:"idx,omitempty" form:"idx,omitempty" url:"idx,omitempty";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct DeleteFavoritePath {
        pub user_id: UUserID => UserID uri:"user_id";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct DeleteFavoriteResult {
        pub success: bool => Success json:"success";
        pub token_user: UUserID => TokenUser json:"tokenuser";
    }
}

pub async fn delete_favorite_wrapper(request: ApiRequest) -> Response {
    let (params, path) = Default::default();
    login_required_path_json(delete_favorite, params, path, request).await
}

pub async fn delete_favorite(
    _remote_addr: &str,
    user: &UserInfo,
    params: &DeleteFavoriteParams,
    path: &DeleteFavoritePath,
    c: &Context,
) -> ApiResult<DeleteFavoriteResult> {
    let user_id = &user.user_id;
    if *user_id != path.user_id {
        return Err(Failure::new(403, ERR_INVALID_USER));
    }

    let level_idx = &params.level_idx;
    let mut root_fav = get_root_fav(user_id, c).await?;
    let mut the_fav = locate_level(&mut root_fav, level_idx).or_fail(500)?;
    let idx = atoi(&params.idx)
        .map_err(Error::from_display)
        .or_fail(500)?;
    the_fav.delete_idx(idx).or_fail(500)?;

    try_write_fav(&root_fav, user_id, c).await?;

    // Brings the favorites in the db up to date.
    try_get_user_favorites(user_id, level_idx, "", true, 1, c).await?;

    Ok(DeleteFavoriteResult {
        success: true,
        token_user: user_id.clone(),
    })
}
