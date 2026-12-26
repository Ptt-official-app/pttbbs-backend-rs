use axum::response::Response;

use super::{ApiRequest, ApiResult, Context, NoParams, UserInfo, login_required_query};
use crate::go_struct;
use crate::pttbbs::bbs::UUserID;

pub const GET_USER_ID_R: &str = "/userid";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct GetUserIDResult {
        pub user_id: UUserID => UserID json:"user_id";

        pub token_user: UUserID => TokenUser json:"tokenuser";
    }
}

pub async fn get_user_id_wrapper(request: ApiRequest) -> Response {
    login_required_query(get_user_id, NoParams::default(), request).await
}

pub async fn get_user_id(
    _remote_addr: &str,
    user: &UserInfo,
    _params: &NoParams,
    _c: &Context,
) -> ApiResult<GetUserIDResult> {
    Ok(GetUserIDResult {
        user_id: user.user_id.clone(),
        token_user: user.user_id.clone(),
    })
}
