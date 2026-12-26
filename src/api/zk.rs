use std::net::SocketAddr;

use axum::extract::ConnectInfo;
use axum::response::Response;

use super::api_login_required::login_required_core;
use super::{ApiRequest, ERR_INVALID_USER, Failure, guest_id, process_failure};
use crate::pttbbs::bbs::UUserID;
use crate::zk::ZkProxy;

pub const ZK_CREATE_CHALLENGE_R: &str = "/challenge";
pub const ZK_GET_CHALLENGE_R: &str = "/challenge/:challenge";
pub const ZK_LINK_VERIFY_R: &str = "/link-verify";
pub const ZK_SMT_ROOT_STATUS_R: &str = "/smt-root/status";
pub const ZK_ISSUER_CERT_STATUS_R: &str = "/issuer-cert/status";

/// `ZKProxyWrapper`: only for users who are logged in. The server gives the address of the other end
/// of the connection as [`ConnectInfo`].
pub async fn zk_proxy_wrapper(zk_proxy: &ZkProxy, request: ApiRequest) -> Response {
    let login = login_required_core(&request.context).await;
    let user = match login.map(|(_, user)| user) {
        Ok(user) if user.user_id == guest_id() => Err(Failure::new(401, ERR_INVALID_USER)),
        login => login.inspect_err(|failure| {
            tracing::error!("unable to pass the login: e: {:?}", failure.error);
        }),
    };
    let user = match user {
        Ok(user) => user,
        Err(failure) => {
            return process_failure(&request.context, &failure, &UUserID::default());
        }
    };

    let request = request.into_request();
    let peer = request.extensions().get::<ConnectInfo<SocketAddr>>();
    let peer = peer
        .expect("the server does not give the address of the peer")
        .0
        .ip();
    zk_proxy.handle(request, peer, Some(user.user_id)).await
}
