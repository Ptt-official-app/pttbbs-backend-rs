use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, GetUserInfoParams, GetUserInfoResult, UserInfo,
    deserialize_user_detail_and_update_db_guest, get_user_info_core, login_required_query,
};
use crate::schema::get_user_detail_by_user_id;
use crate::types::now_nano_ts;

pub const GET_MY_USER_INFO_R: &str = "/user/me";

pub async fn get_my_user_info_wrapper(request: ApiRequest) -> Response {
    login_required_query(get_my_user_info, GetUserInfoParams::default(), request).await
}

/// The info of the user of the access token.
///
/// The user is looked up by user id, because the username is not the user id (`gen_username`
/// assigns a random username on registration).
pub async fn get_my_user_info(
    _remote_addr: &str,
    user: &UserInfo,
    _params: &GetUserInfoParams,
    _c: &Context,
) -> ApiResult<GetUserInfoResult> {
    let user_detail = async {
        // special treatment to the guest
        if user.is_guest() {
            return deserialize_user_detail_and_update_db_guest(now_nano_ts()).await;
        }
        get_user_detail_by_user_id(&user.user_id).await
    };
    get_user_info_core(user, user_detail).await
}
