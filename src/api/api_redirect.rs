use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, Params, RedirectResult, UserInfo, process_failure,
    process_redirect_result, remote_addr, verify_is_over18,
};
use crate::pttbbs::bbs::UUserID;

/// `RedirectQuery`.
pub async fn redirect_query<P: Params>(
    handler: impl AsyncFnOnce(&str, &UserInfo, &P, &Context) -> RedirectResult,
    mut params: P,
    request: ApiRequest,
) -> Response {
    let bound = request.context.bind_query(&mut params);
    redirect_process(handler, bound, &params, &request.context).await
}

/// `RedirectFormJSON`.
pub async fn redirect_form_json<P: Params>(
    handler: impl AsyncFnOnce(&str, &UserInfo, &P, &Context) -> RedirectResult,
    mut params: P,
    mut request: ApiRequest,
) -> Response {
    let bound = request.bind_json_or_form(&mut params).await;
    redirect_process(handler, bound, &params, &request.context).await
}

async fn redirect_process<P: Params>(
    handler: impl AsyncFnOnce(&str, &UserInfo, &P, &Context) -> RedirectResult,
    bound: ApiResult<()>,
    params: &P,
    c: &Context,
) -> Response {
    let remote_addr = match bound.and_then(|()| remote_addr(c, 403)) {
        Ok(remote_addr) => remote_addr,
        Err(failure) => return process_failure(c, &failure, &UUserID::default()),
    };
    let user = UserInfo::guest(verify_is_over18(c));
    let result = handler(remote_addr, &user, params, c).await;
    process_redirect_result(c, result, &user.user_id)
}
