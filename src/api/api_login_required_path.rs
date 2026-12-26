use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, Params, UserInfo, login_required_core, process_failure,
    process_result,
};
use crate::gocompat::GoValue;
use crate::pttbbs::bbs::UUserID;
use crate::schema::{UserVisit, update_user_visit};
use crate::types::now_nano_ts;

/// `LoginRequiredPathJSON`.
pub async fn login_required_path_json<P: Params, Q: Params, R: GoValue>(
    handler: impl AsyncFnOnce(&str, &UserInfo, &P, &Q, &Context) -> ApiResult<R>,
    mut params: P,
    path: Q,
    mut request: ApiRequest,
) -> Response {
    let bound = request.bind_json(&mut params).await;
    login_required_path_process(handler, bound, &params, path, &request.context).await
}

/// `LoginRequiredPathQuery`.
pub async fn login_required_path_query<P: Params, Q: Params, R: GoValue>(
    handler: impl AsyncFnOnce(&str, &UserInfo, &P, &Q, &Context) -> ApiResult<R>,
    mut params: P,
    path: Q,
    request: ApiRequest,
) -> Response {
    let bound = request.context.bind_query(&mut params);
    login_required_path_process(handler, bound, &params, path, &request.context).await
}

async fn login_required_path_process<P: Params, Q: Params, R: GoValue>(
    handler: impl AsyncFnOnce(&str, &UserInfo, &P, &Q, &Context) -> ApiResult<R>,
    bound: ApiResult<()>,
    params: &P,
    mut path: Q,
    c: &Context,
) -> Response {
    let login = async {
        bound?;
        c.bind_uri(&mut path)?;
        login_required_core(c).await
    };
    let (remote_addr, user) = match login.await {
        Ok(login) => login,
        Err(failure) => return process_failure(c, &failure, &UUserID::default()),
    };
    if !user.is_guest() {
        let user_visit = UserVisit {
            user_id: user.user_id.clone(),
            action: format!("{}:{}", c.method(), c.path()),
            update_nano_ts: now_nano_ts(),
        };
        // Only counts the visitors, so a failure must not fail the request.
        let _ = update_user_visit(&user_visit).await;
    }
    let result = handler(remote_addr, &user, params, &path, c).await;
    process_result(c, result, &user.user_id)
}
