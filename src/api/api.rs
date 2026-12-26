//! Handlers without a login: the user is always a guest.

use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, ERR_INVALID_REMOTE_ADDR, Failure, Params, UserInfo,
    is_valid_remote_addr, process_failure, process_result, see_other, verify_is_over18,
};
use crate::gocompat::GoValue;
use crate::pttbbs::bbs::UUserID;
use crate::types::FRONTEND_PREFIX;

/// `JSON`.
pub async fn json<P: Params, R: GoValue>(
    handler: impl AsyncFnOnce(&str, &UserInfo, &P, &Context) -> ApiResult<R>,
    mut params: P,
    mut request: ApiRequest,
) -> Response {
    let bound = request.bind_json(&mut params).await;
    process(handler, bound, &params, &request.context).await
}

/// `Form`.
pub async fn form<P: Params, R: GoValue>(
    handler: impl AsyncFnOnce(&str, &UserInfo, &P, &Context) -> ApiResult<R>,
    mut params: P,
    mut request: ApiRequest,
) -> Response {
    let bound = request.bind_form(&mut params).await;
    process(handler, bound, &params, &request.context).await
}

/// `FormJSON`.
pub async fn form_json<P: Params, R: GoValue>(
    handler: impl AsyncFnOnce(&str, &UserInfo, &P, &Context) -> ApiResult<R>,
    mut params: P,
    mut request: ApiRequest,
) -> Response {
    let bound = request.bind_json_or_form(&mut params).await;
    process(handler, bound, &params, &request.context).await
}

/// `FormLogout`. It binds nothing, ignores the result and redirects to the frontend.
pub async fn form_logout<P: Params, R>(
    handler: impl AsyncFnOnce(&str, &UserInfo, &P, &Context) -> ApiResult<R>,
    params: P,
    request: ApiRequest,
) -> Response {
    let c = &request.context;
    let remote_addr = match remote_addr(c, 400) {
        Ok(remote_addr) => remote_addr,
        Err(failure) => return process_failure(c, &failure, &UUserID::default()),
    };
    let user = UserInfo::guest(verify_is_over18(c));
    let _ = handler(remote_addr, &user, &params, c).await;
    see_other(c, &FRONTEND_PREFIX.get())
}

/// `Query`.
pub async fn query<P: Params, R: GoValue>(
    handler: impl AsyncFnOnce(&str, &UserInfo, &P, &Context) -> ApiResult<R>,
    mut params: P,
    request: ApiRequest,
) -> Response {
    let bound = request.context.bind_query(&mut params);
    process(handler, bound, &params, &request.context).await
}

async fn process<P: Params, R: GoValue>(
    handler: impl AsyncFnOnce(&str, &UserInfo, &P, &Context) -> ApiResult<R>,
    bound: ApiResult<()>,
    params: &P,
    c: &Context,
) -> Response {
    let result = async {
        bound?;
        let remote_addr = remote_addr(c, 400)?;
        let user = UserInfo::guest(verify_is_over18(c));
        handler(remote_addr, &user, params, c).await
    };
    process_result(c, result.await, &UUserID::default())
}

/// `c.ClientIP()` without spaces around it. `status_code` is for a request without one.
pub(super) fn remote_addr(c: &Context, status_code: isize) -> ApiResult<&str> {
    let remote_addr = c.client_ip().trim();
    if !is_valid_remote_addr(remote_addr) {
        return Err(Failure::new(status_code, ERR_INVALID_REMOTE_ADDR));
    }
    Ok(remote_addr)
}
