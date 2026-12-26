use axum::http::header::{CACHE_CONTROL, HeaderValue, SET_COOKIE};
use axum::response::Response;
use tokio::fs::File;
use tokio::io::AsyncReadExt;

use super::{
    ApiResult, Context, ERR_FILE_NOT_FOUND, ERR_INVALID_CSRF_TOKEN, ERR_INVALID_PATH,
    ERR_INVALID_TOKEN, Failure, OrFail, UserInfo, VerifiedToken, mime_type, parse_claim_int,
    parse_jwt, process_failure, process_string_result, verify_access_token,
};
use crate::go_struct;
use crate::gocompat::Duration;
use crate::gocompat::error::Result;
use crate::gocompat::jwt::sign_hs256;
use crate::gocompat::query::query_escape;
use crate::pttbbs::bbs::UUserID;
use crate::types::{
    CLIENT_TYPE_APP, CSRF_SECRET, CSRF_TOKEN, CSRF_TOKEN_TS, CSRF_TOKEN_TS_DURATION, DEV,
    IS_OVER_18_NAME, IS_OVER_18_VALUE, SERVICE_MODE, now_ts,
};

const CSRF_TOKEN_IN_PAGE: &[u8] = b"__CSRFTOKEN__";

go_struct! {
    struct CSRFClaims {
        expire: isize => Expire json:"exp";
    }
}

pub fn verify_is_over18(c: &Context) -> bool {
    c.cookie(&IS_OVER_18_NAME.get()) == IS_OVER_18_VALUE.get()
}

/// Verifies the access token (and the csrf-token for web clients).
///
///   - no access token: GUEST, no error.
///   - invalid / expired access token: `ERR_INVALID_TOKEN`.
///   - valid access token but invalid csrf-token: `ERR_INVALID_CSRF_TOKEN`.
pub async fn verify_jwt(c: &Context) -> Result<UserInfo> {
    let token = c.access_token();
    if token.is_empty() {
        return Ok(UserInfo::guest(false));
    }

    let VerifiedToken {
        user_id,
        client_type,
        is_over18,
        ..
    } = verify_access_token(&token).await?;
    let user = UserInfo::new(user_id, is_over18);

    if client_type.0 == CLIENT_TYPE_APP {
        return Ok(user);
    }

    // no checking X-CSRFToken in dev mode.
    if SERVICE_MODE.get().0 == DEV {
        return Ok(user);
    }

    let csrf_token = c.header("X-CSRFToken");
    if csrf_token.is_empty()
        || csrf_token != c.cookie(&CSRF_TOKEN.get())
        || !is_valid_csrf_token(&csrf_token)
    {
        return Err(ERR_INVALID_CSRF_TOKEN);
    }

    Ok(user)
}

/// The user of the request for login-required apis.
///
/// The request is processed as GUEST if there is no access token, or the csrf-token is invalid.
/// It fails with 401 if the access token is invalid or expired,
/// so the client knows that the user is no longer logged-in,
/// instead of silently being processed as GUEST.
pub async fn get_login_user(c: &Context) -> ApiResult<UserInfo> {
    match verify_jwt(c).await {
        Err(e) if e == ERR_INVALID_CSRF_TOKEN => Ok(UserInfo::guest(false)),
        Err(e) if e == ERR_INVALID_TOKEN => Err(Failure::new(401, e)),
        verified => verified.or_fail(500),
    }
}

pub fn create_csrf_token() -> Result<String> {
    let claims = CSRFClaims {
        expire: now_ts().0 as isize + CSRF_TOKEN_TS.get(),
    };
    sign_hs256(&claims, &CSRF_SECRET.get())
}

pub fn is_valid_csrf_token(raw: &str) -> bool {
    let expire =
        parse_jwt(raw, &CSRF_SECRET.get()).and_then(|claims| parse_claim_int(&claims, "exp"));
    // The token of a client without any expiration counts as expired.
    expire.is_ok_and(|expire| now_ts().0 as isize <= expire)
}

/// Answers with the file, and a csrf-token in it.
pub async fn process_csrf_content(
    filename: &str,
    cache_control_max_age: isize,
    c: &Context,
) -> Response {
    let content = async {
        let mut content = read_file(filename).await?;
        embed_csrf_token(&mut content, c).or_fail(500)?;
        ApiResult::Ok(content)
    };
    let content = match content.await {
        Ok(content) => content,
        Err(failure) => return process_failure(c, &failure, &UUserID::default()),
    };

    // The content contains the per-user csrf-token, it must not be stored by shared caches.
    let cache_control = format!("private, max-age={cache_control_max_age}");
    if let Ok(cache_control) = HeaderValue::try_from(cache_control) {
        c.add_response_header(CACHE_CONTROL, cache_control);
    }

    process_string_result(c, content, mime_type(&extension(filename)))
}

async fn read_file(filename: &str) -> ApiResult<Vec<u8>> {
    let mut file = File::open(filename)
        .await
        .map_err(|_| Failure::new(404, ERR_FILE_NOT_FOUND))?;
    let mut content = Vec::new();
    file.read_to_end(&mut content)
        .await
        .map_err(|_| Failure::new(500, ERR_INVALID_PATH))?;
    Ok(content)
}

fn embed_csrf_token(content: &mut Vec<u8>, c: &Context) -> Result<()> {
    // The cookie is client-controlled: reuse it only if it is a valid (signed and not expired) token.
    // Otherwise an expired token would be embedded in the page, and an arbitrary cookie value
    // would be reflected into the HTML.
    let mut csrf_token = c.cookie(&CSRF_TOKEN.get());
    if !is_valid_csrf_token(&csrf_token) {
        csrf_token = create_csrf_token()?;
        let expire = CSRF_TOKEN_TS_DURATION.get();
        set_cookie(c, &CSRF_TOKEN.get(), &csrf_token, expire, true);
    }
    let mut places = content.windows(CSRF_TOKEN_IN_PAGE.len());
    if let Some(start) = places.position(|text| text == CSRF_TOKEN_IN_PAGE) {
        content.splice(start..start + CSRF_TOKEN_IN_PAGE.len(), csrf_token.bytes());
    }
    Ok(())
}

/// `filepath.Ext`.
fn extension(filename: &str) -> String {
    let name = filename.rsplit('/').next().unwrap_or_default();
    let extension = name.rfind('.').map_or("", |dot| &name[dot..]);
    extension.to_string()
}

pub fn set_cookie(
    c: &Context,
    name: &str,
    value: &str,
    expire_duration: Duration,
    is_http_only: bool,
) {
    #[cfg(test)]
    if super::testinit::is_test() {
        return;
    }
    if c.is_nil() {
        return;
    }
    let max_age = expire_duration.0 / Duration::from_secs(1).0;
    add_cookie(c, name, value, max_age, is_http_only);
}

pub fn remove_cookie(c: &Context, name: &str, is_http_only: bool) {
    if c.is_nil() {
        return;
    }
    add_cookie(c, name, "", -1, is_http_only);
}

/// `c.SetCookie`. A `max_age` of 0 makes a cookie of the browser session, and a negative one
/// removes the cookie.
fn add_cookie(c: &Context, name: &str, value: &str, max_age: i64, is_http_only: bool) {
    if !is_token(name) {
        return;
    }
    let max_age = match max_age {
        0 => String::new(),
        max_age => format!("; Max-Age={}", max_age.max(0)),
    };
    let http_only = if is_http_only { "; HttpOnly" } else { "" };
    // Lax: browsers do not send the session cookies on cross-site POSTs (e.g. forged logout).
    let cookie = format!(
        "{name}={}; Path=/{max_age}{http_only}; Secure; SameSite=Lax",
        query_escape(value)
    );
    if let Ok(cookie) = HeaderValue::try_from(cookie) {
        c.add_response_header(SET_COOKIE, cookie);
    }
}

/// Go drops a cookie whose name is not a token.
fn is_token(name: &str) -> bool {
    let is_token_byte = |b: u8| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b);
    !name.is_empty() && name.bytes().all(is_token_byte)
}
