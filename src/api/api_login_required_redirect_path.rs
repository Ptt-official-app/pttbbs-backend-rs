use axum::response::Response;

use super::{
    ApiRequest, Context, Params, RedirectResult, UserInfo, login_required_core, process_failure,
    process_redirect_result,
};
use crate::pttbbs::bbs::UUserID;

/// `LoginRequiredRedirectPathQuery`. Unlike the other handlers with a path, it records no visit.
pub async fn login_required_redirect_path_query<P: Params, Q: Params>(
    handler: impl AsyncFnOnce(&str, &UserInfo, &P, &Q, &Context) -> RedirectResult,
    mut params: P,
    mut path: Q,
    request: ApiRequest,
) -> Response {
    let c = &request.context;
    let login = async {
        c.bind_query(&mut params)?;
        c.bind_uri(&mut path)?;
        login_required_core(c).await
    };
    let (remote_addr, user) = match login.await {
        Ok(login) => login,
        Err(failure) => return process_failure(c, &failure, &UUserID::default()),
    };
    let result = handler(remote_addr, &user, &params, &path, c).await;
    process_redirect_result(c, result, &user.user_id)
}
