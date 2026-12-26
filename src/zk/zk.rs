use std::net::IpAddr;
use std::panic::resume_unwind;

use axum::body::{Body, to_bytes};
use axum::http::header::{
    ACCESS_CONTROL_ALLOW_CREDENTIALS, ACCESS_CONTROL_ALLOW_HEADERS, ACCESS_CONTROL_ALLOW_METHODS,
    ACCESS_CONTROL_ALLOW_ORIGIN, CONTENT_LENGTH, SET_COOKIE,
};
use axum::http::{Request, StatusCode};

use super::reverse_proxy::{Response, ReverseProxy, relayed};
use super::types::VerifyResponse;
use crate::gocompat::error::{Error, Result};
use crate::gocompat::{Duration, json};
use crate::pttbbs::bbs::UUserID;
use crate::schema::set_user_is_government_id_over18;
use crate::types::{ZK_PREFIX, ZK_RESPONSE_HEADER_TIMEOUT_TS, now_nano_ts};

/// Keeps the PTT session out of the ZK verifier, which is a
/// separate service: the access/refresh cookies have Path "/".
pub struct ZkProxy {
    proxy: ReverseProxy,
    is_link_verify: bool,
}

pub fn new_zk_proxy() -> ZkProxy {
    ZkProxy::new(false)
}

/// It also stores that the user is verified.
pub fn new_zk_link_verify_proxy() -> ZkProxy {
    ZkProxy::new(true)
}

impl ZkProxy {
    fn new(is_link_verify: bool) -> Self {
        let timeout = Duration::from_secs(ZK_RESPONSE_HEADER_TIMEOUT_TS.get() as i64);
        ZkProxy {
            // Without a timeout, a hanging verifier would
            // hold the requests (and the client connections) indefinitely.
            proxy: ReverseProxy::new(&ZK_PREFIX.get(), timeout),
            is_link_verify,
        }
    }

    /// Sends the request on. `peer` is the other end of the connection, not what a header says, and
    /// `user_id` the user who is logged in.
    pub async fn handle(
        &self,
        request: Request<Body>,
        peer: IpAddr,
        user_id: Option<UUserID>,
    ) -> Response {
        let response = match self.proxy.forward(request, peer).await {
            Ok(response) => self.modify_response(response, user_id).await,
            Err(e) => Err(e),
        };
        response.unwrap_or_else(|e| {
            tracing::error!("http: proxy error: {e}");
            let mut response = Response::new(Body::empty());
            *response.status_mut() = StatusCode::BAD_GATEWAY;
            response
        })
    }

    pub(super) async fn modify_response(
        &self,
        response: Response,
        user_id: Option<UUserID>,
    ) -> Result<Response> {
        let (mut parts, mut body) = response.into_parts();
        remove_upstream_only_headers(&mut parts.headers);
        if self.is_link_verify && parts.status == StatusCode::OK {
            let bytes = to_bytes(body, usize::MAX).await.map_err(|e| {
                tracing::error!("ZKLinkVerifyProxy: Failed to read ZK verifier response body: {e}");
                Error::from_display(e)
            })?;
            body = Body::from(bytes.clone());
            // A task of its own runs to its end when the client goes away.
            let recorded = tokio::spawn(async move { record_verification(&bytes, user_id).await });
            // Nothing aborts the task, so the error is a panic.
            recorded
                .await
                .unwrap_or_else(|error| resume_unwind(error.into_panic()))?;
        }
        let has_length = parts.headers.contains_key(CONTENT_LENGTH);
        Ok(Response::from_parts(parts, relayed(body, has_length)))
    }
}

/// Drops the upstream CORS headers (the API sets its own)
/// and Set-Cookie, so the upstream cannot set cookies on the API origin.
fn remove_upstream_only_headers(headers: &mut axum::http::HeaderMap) {
    for name in [
        ACCESS_CONTROL_ALLOW_ORIGIN,
        ACCESS_CONTROL_ALLOW_METHODS,
        ACCESS_CONTROL_ALLOW_HEADERS,
        ACCESS_CONTROL_ALLOW_CREDENTIALS,
        SET_COOKIE,
    ] {
        headers.remove(name);
    }
}

async fn record_verification(body: &[u8], user_id: Option<UUserID>) -> Result<()> {
    let mut verify_response: Option<VerifyResponse> = None;
    json::from_slice(body, &mut verify_response).map_err(|e| {
        tracing::error!("ZKLinkVerifyProxy: unable to unmarshal: bodyBytes: {body:?} e: {e}");
        Error::from_display(e)
    })?;
    let Some(verify_response) = verify_response else {
        panic!("the ZK verifier answered null");
    };
    if !verify_response.verified {
        return Ok(());
    }
    let Some(user_id) = user_id else {
        return Ok(());
    };
    set_user_is_government_id_over18(&user_id, now_nano_ts()).await
}
