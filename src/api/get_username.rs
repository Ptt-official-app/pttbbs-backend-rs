use axum::response::Response;

use super::{ApiRequest, ApiResult, Context, NoParams, OrFail, UserInfo, login_required_query};
use crate::go_struct;
use crate::pttbbs::api::GUEST;
use crate::pttbbs::bbs::UUserID;
use crate::schema::get_user_name_info;

pub const GET_USERNAME_R: &str = "/username";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct GetUsernameResult {
        pub username: String => Username json:"username";

        /// Never set, as in Go.
        pub token_user: UUserID => TokenUser json:"tokenuser";
    }
}

pub async fn get_username_wrapper(request: ApiRequest) -> Response {
    login_required_query(get_username, NoParams::default(), request).await
}

pub async fn get_username(
    _remote_addr: &str,
    user: &UserInfo,
    _params: &NoParams,
    _c: &Context,
) -> ApiResult<GetUsernameResult> {
    let user_name_info = get_user_name_info(&user.user_id).await.or_fail(500)?;
    Ok(GetUsernameResult {
        username: user_name_info.map_or_else(|| GUEST.get(), |info| info.username),
        ..Default::default()
    })
}
