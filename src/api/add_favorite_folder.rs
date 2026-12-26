use axum::response::Response;

use super::{
    AddFavoriteResult, ApiRequest, ApiResult, Context, DEFAULT_FAV_TITLE, ERR_INVALID_USER,
    Failure, OrFail, UserInfo, get_root_fav, locate_level, login_required_path_json,
    post_add_favorite,
};
use crate::go_struct;
use crate::pttbbs::bbs::UUserID;
use crate::schema::LevelIdx;

pub const ADD_FAVORITE_FOLDER_R: &str = "/user/:user_id/favorites/addfolder";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct AddFavoriteFolderParams {
        pub level_idx: LevelIdx => LevelIdx json:"level_idx,omitempty" form:"level_idx,omitempty" url:"level_idx,omitempty";
        pub title: String => Title json:"title,omitempty" form:"title,omitempty" url:"title,omitempty";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct AddFavoriteFolderPath {
        pub user_id: UUserID => UserID uri:"user_id";
    }
}

pub async fn add_favorite_folder_wrapper(request: ApiRequest) -> Response {
    let (params, path) = Default::default();
    login_required_path_json(add_favorite_folder, params, path, request).await
}

pub async fn add_favorite_folder(
    _remote_addr: &str,
    user: &UserInfo,
    params: &AddFavoriteFolderParams,
    path: &AddFavoriteFolderPath,
    c: &Context,
) -> ApiResult<AddFavoriteResult> {
    let user_id = &user.user_id;
    if *user_id != path.user_id {
        return Err(Failure::new(403, ERR_INVALID_USER));
    }

    let level_idx = &params.level_idx;
    let mut root_fav = get_root_fav(user_id, c).await?;
    let mut the_fav = locate_level(&mut root_fav, level_idx).or_fail(500)?;
    let title = if params.title.is_empty() {
        DEFAULT_FAV_TITLE
    } else {
        &params.title
    };
    let idx = the_fav.add_folder(title).or_fail(500)?;

    post_add_favorite(user_id, &root_fav, level_idx, idx, c, false).await
}
