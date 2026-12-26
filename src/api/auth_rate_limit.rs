use axum::extract::Request;
use axum::middleware::Next;
use axum::response::Response;

use super::{Context, ERR_TOO_MANY_ATTEMPTS, Failure, process_failure};
use crate::pttbbs::bbs::UUserID;
use crate::schema::incr_auth_rate_limit;
use crate::types::{AUTH_RATE_LIMIT_PER_IP, AUTH_RATE_LIMIT_WINDOW_TS_DURATION};

/// Limits the requests per client ip to the login and register apis, for
/// `axum::middleware::from_fn`.
///
/// The per-account limit of `check_2fa_token` does not stop one client from guessing codes across
/// many accounts, or from sending mails to any address through attemptregister.
pub async fn auth_rate_limit_by_ip(request: Request, next: Next) -> Response {
    let (parts, body) = request.into_parts();
    let c = Context::new(parts.clone());
    if is_over_limit(c.client_ip()).await {
        let failure = Failure::new(429, ERR_TOO_MANY_ATTEMPTS);
        return process_failure(&c, &failure, &UUserID::default());
    }
    next.run(Request::from_parts(parts, body)).await
}

async fn is_over_limit(client_ip: &str) -> bool {
    match incr_auth_rate_limit(client_ip, AUTH_RATE_LIMIT_WINDOW_TS_DURATION.get()).await {
        Ok(count) => count > AUTH_RATE_LIMIT_PER_IP.get(),
        Err(e) => {
            // The apis behind this limit need redis as well, so they fail on their own.
            tracing::error!("unable to incr_auth_rate_limit: client_ip: {client_ip} e: {e}");
            false
        }
    }
}
