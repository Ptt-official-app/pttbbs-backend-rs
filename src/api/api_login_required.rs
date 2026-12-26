use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, Params, UserInfo, get_login_user, process_failure,
    process_result, remote_addr,
};
use crate::gocompat::GoValue;
use crate::pttbbs::bbs::UUserID;

/// `LoginRequiredJSON`.
pub async fn login_required_json<P: Params, R: GoValue>(
    handler: impl AsyncFnOnce(&str, &UserInfo, &P, &Context) -> ApiResult<R>,
    mut params: P,
    mut request: ApiRequest,
) -> Response {
    let bound = request.bind_json(&mut params).await;
    login_required_process(handler, bound, &params, &request.context).await
}

/// `LoginRequiredQuery`.
pub async fn login_required_query<P: Params, R: GoValue>(
    handler: impl AsyncFnOnce(&str, &UserInfo, &P, &Context) -> ApiResult<R>,
    mut params: P,
    request: ApiRequest,
) -> Response {
    let bound = request.context.bind_query(&mut params);
    login_required_process(handler, bound, &params, &request.context).await
}

async fn login_required_process<P: Params, R: GoValue>(
    handler: impl AsyncFnOnce(&str, &UserInfo, &P, &Context) -> ApiResult<R>,
    bound: ApiResult<()>,
    params: &P,
    c: &Context,
) -> Response {
    let login = async {
        bound?;
        login_required_core(c).await
    };
    let (remote_addr, user) = match login.await {
        Ok(login) => login,
        Err(failure) => return process_failure(c, &failure, &UUserID::default()),
    };
    let result = handler(remote_addr, &user, params, c).await;
    process_result(c, result, &user.user_id)
}

/// The remote address and the user, who may be a guest.
pub(super) async fn login_required_core(c: &Context) -> ApiResult<(&str, UserInfo)> {
    let remote_addr = remote_addr(c, 403)?;
    let user = get_login_user(c).await?;
    Ok((remote_addr, user))
}
