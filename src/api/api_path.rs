use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, Params, UserInfo, process_result, remote_addr, verify_is_over18,
};
use crate::gocompat::GoValue;
use crate::pttbbs::bbs::UUserID;

/// `PathQuery`.
pub async fn path_query<P: Params, Q: Params, R: GoValue>(
    handler: impl AsyncFnOnce(&str, &UserInfo, &P, &Q, &Context) -> ApiResult<R>,
    mut params: P,
    mut path: Q,
    request: ApiRequest,
) -> Response {
    let c = &request.context;
    let result = async {
        c.bind_query(&mut params)?;
        c.bind_uri(&mut path)?;
        let remote_addr = remote_addr(c, 403)?;
        let user = UserInfo::guest(verify_is_over18(c));
        handler(remote_addr, &user, &params, &path, c).await
    };
    process_result(c, result.await, &UUserID::default())
}
