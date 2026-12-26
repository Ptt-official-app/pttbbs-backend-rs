use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, ERR_ALREADY_EXISTS, ERR_INVALID_REMOTE_ADDR, Failure, UserInfo,
    login_required_json,
};
use crate::go_struct;
use crate::gocompat::Slice;
use crate::pttbbs::bbs::UUserID;
use crate::schema::{Client, ERR_CLIENT_ALREADY_EXISTS, create_client};
use crate::types::ClientType;

pub const REGISTER_CLIENT_R: &str = "/client/register";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct RegisterClientParams {
        pub client_id: String => ClientID json:"client_id";
        pub client_type: ClientType => ClientType json:"client_type";
        pub redirect_uris: Slice<String> => RedirectURIs json:"redirect_uris";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct RegisterClientResult {
        pub token_user: UUserID => TokenUser json:"tokenuser,omitempty";
    }
}

pub async fn register_client_wrapper(request: ApiRequest) -> Response {
    login_required_json(register_client, RegisterClientParams::default(), request).await
}

pub async fn register_client(
    remote_addr: &str,
    user: &UserInfo,
    params: &RegisterClientParams,
    _c: &Context,
) -> ApiResult<RegisterClientResult> {
    if !is_register_client_valid_remote_addr(remote_addr) {
        return Err(Failure::new(401, ERR_INVALID_REMOTE_ADDR));
    }

    let client = Client::new(
        params.client_id.clone(),
        params.client_type.clone(),
        params.redirect_uris.clone(),
        remote_addr.to_string(),
    );
    match create_client(&client).await {
        Ok(()) => Ok(RegisterClientResult {
            token_user: user.user_id.clone(),
        }),
        Err(e) if e == ERR_CLIENT_ALREADY_EXISTS => Err(Failure::new(409, ERR_ALREADY_EXISTS)),
        Err(e) => Err(Failure::new(500, e)),
    }
}

/// Unlike `is_local_remote_addr`, this refuses `::1`, as in Go.
fn is_register_client_valid_remote_addr(remote_addr: &str) -> bool {
    #[cfg(test)]
    if super::testinit::is_test() {
        return true;
    }
    matches!(remote_addr, "127.0.0.1" | "localhost")
}
