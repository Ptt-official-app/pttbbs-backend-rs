use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, GetUserIDResult, NoParams, UserInfo, get_user_id, query,
};

pub async fn get_user_id_all_guest_wrapper(request: ApiRequest) -> Response {
    query(get_user_id_all_guest, NoParams::default(), request).await
}

pub async fn get_user_id_all_guest(
    remote_addr: &str,
    user: &UserInfo,
    params: &NoParams,
    c: &Context,
) -> ApiResult<GetUserIDResult> {
    get_user_id(remote_addr, user, params, c).await
}
