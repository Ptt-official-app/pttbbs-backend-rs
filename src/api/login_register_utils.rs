use super::{
    Context, ERR_INVALID_TOKEN, ERR_NO_EMAIL, ERR_NO_USER_ID, ERR_NO_USERNAME,
    ERR_TOO_MANY_ATTEMPTS, INIT_USERNAME_PREFIX, INIT_USERNAME_RANDOM_LEN, guest_id, remove_cookie,
    set_cookie,
};
use crate::gocompat::Duration;
use crate::gocompat::error::{Error, Result};
use crate::oidc::oidc::claims::TokenClaims;
use crate::oidc::op::ACCESS_TOKEN_TYPE_JWT;
use crate::oidcop::PROVIDER;
use crate::oidcop::op::access_token::CreatedTokens;
use crate::oidcop::op::storage::{StorageError, TokenRequest};
use crate::pttbbs::bbs::UUserID;
use crate::schema::{self, ERR_NOT_FOUND, OIDCAuthRequest, UserEmail};
use crate::types::{
    ACCESS_TOKEN_EXPIRE_TS_DURATION, ACCESS_TOKEN_NAME, CLIENT_TYPE_APP, CLIENT_TYPE_WEB,
    ClientType, EXPIRE_ATTEMPT_LOGIN_EMAIL_TS_DURATION,
    EXPIRE_ATTEMPT_REGISTER_USER_EMAIL_TS_DURATION, MAX_2FA_ATTEMPT, MAX_2FA_TOKEN,
    MAX_2FA_TOKEN_STR_PROMPT, REFRESH_TOKEN_EXPIRE_TS_DURATION, REFRESH_TOKEN_NAME, TEMPLATE_EMAIL,
    TEMPLATE_TOKEN, TEMPLATE_URL, TEMPLATE_USER, WEB_CLIENT_ID, err_recover, now_nano_ts,
};
use crate::utils::{gen_random_int64, gen_random_string, send_email};

const NIL_POINTER: &str = "runtime error: invalid memory address or nil pointer dereference";

pub fn set_token_to_cookie(c: &Context, access_token: &str, refresh_token: &str) {
    let expire = ACCESS_TOKEN_EXPIRE_TS_DURATION.get();
    set_cookie(c, &ACCESS_TOKEN_NAME.get(), access_token, expire, true);
    let expire = REFRESH_TOKEN_EXPIRE_TS_DURATION.get();
    set_cookie(c, &REFRESH_TOKEN_NAME.get(), refresh_token, expire, true);
}

pub fn remove_token_from_cookie(c: &Context) {
    remove_cookie(c, &ACCESS_TOKEN_NAME.get(), true);
    remove_cookie(c, &REFRESH_TOKEN_NAME.get(), true);
}

pub async fn gen_2fa_token_and_send_email(
    user_id: &UUserID,
    username: &str,
    email: &str,
    title: &str,
    template: &str,
    expire_ts: Duration,
) -> Result<()> {
    let token = gen_2fa_token()?;
    schema::set_2fa(user_id, email, &token, expire_ts).await?;
    let content = template
        .replace(TEMPLATE_USER, username)
        .replace(TEMPLATE_TOKEN, &token);
    send_email(&[email], title, &content).await
}

pub fn gen_2fa_token() -> Result<String> {
    let rand_int = gen_random_int64(MAX_2FA_TOKEN.get())?;
    Ok(sprintf_int(&MAX_2FA_TOKEN_STR_PROMPT.get(), rand_int))
}

/// Verifies the 2FA token of the user.
///
/// Every call counts as an attempt (before the token is compared),
/// so concurrent guesses can not bypass the limit.
/// After MAX_2FA_ATTEMPT attempts the token is removed and the user needs to
/// wait until the attempt window expires.
/// The token is removed after a successful verification, so it can be used only once.
pub async fn check_2fa_token(user_id: &UUserID, token: &str) -> Result<()> {
    let window = EXPIRE_ATTEMPT_LOGIN_EMAIL_TS_DURATION.get();
    let attempts = schema::incr_2fa_attempt(user_id, window).await?;
    if attempts > MAX_2FA_ATTEMPT.get() {
        let _ = schema::delete_2fa(user_id).await;
        return Err(ERR_TOO_MANY_ATTEMPTS);
    }

    let Ok(two_fa_db) = schema::get_2fa(user_id).await else {
        return Err(ERR_INVALID_TOKEN);
    };
    if token.is_empty() {
        return Err(ERR_INVALID_TOKEN);
    }
    let Some(two_fa_db) = two_fa_db else {
        panic!("the 2FA token of {user_id} is stored as null");
    };
    if !is_equal_in_constant_time(token.as_bytes(), two_fa_db.token.as_bytes()) {
        return Err(ERR_INVALID_TOKEN);
    }

    schema::delete_2fa(user_id).await?;
    let _ = schema::reset_2fa_attempt(user_id).await;
    Ok(())
}

/// `subtle.ConstantTimeCompare`.
fn is_equal_in_constant_time(a: &[u8], b: &[u8]) -> bool {
    let difference = a.iter().zip(b).fold(0, |sum, (a, b)| sum | (a ^ b));
    a.len() == b.len() && std::hint::black_box(difference) == 0
}

pub async fn gen_email_verification_token_and_send_email(
    email: &str,
    title: &str,
    url: &str,
    template: &str,
) -> Result<()> {
    let expire = EXPIRE_ATTEMPT_REGISTER_USER_EMAIL_TS_DURATION.get();
    let token = schema::set_email_verification(email, expire).await?;
    let the_url = format!("{url}?token={token}");
    let content = replace_email_verification_template(template, "", email, &the_url);
    send_email(&[email], title, &content).await
}

pub async fn get_email_from_email_verification_token(token: &str) -> Result<String> {
    let email_token_db = schema::get_email_verification(token).await?;
    Ok(email_token_db.email)
}

pub fn replace_email_verification_template(
    template: &str,
    user: &str,
    email: &str,
    url: &str,
) -> String {
    template
        .replace(TEMPLATE_EMAIL, email)
        .replace(TEMPLATE_URL, url)
        .replace(TEMPLATE_USER, user)
}

pub async fn gen_user_id(email: &str) -> Result<UUserID> {
    let update_nano_ts = now_nano_ts();
    for the_loop in 0..3 {
        for _ in 0..3 {
            let user_id = (0..=the_loop).map(|_| gen_random_string()).collect();
            let user_id = UUserID(user_id);
            let created = schema::create_user_email(&user_id, email, true, update_nano_ts).await;
            if created.is_ok() {
                return Ok(user_id);
            }
        }
    }
    Err(ERR_NO_USER_ID)
}

pub async fn gen_username(user_id: &UUserID) -> Result<String> {
    let update_nano_ts = now_nano_ts();
    for the_loop in 0..3 {
        for _ in 0..3 {
            let length = INIT_USERNAME_RANDOM_LEN + the_loop;
            let the_random: String = (0..=the_loop)
                .map(|_| gen_random_string()[..length].to_string())
                .collect();
            let username = format!("{INIT_USERNAME_PREFIX}.{the_random}");
            let created = schema::create_username(user_id, &username, update_nano_ts).await;
            if created.is_ok() {
                return Ok(username);
            }
        }
    }
    Err(ERR_NO_USERNAME)
}

/// Panics without a [`PROVIDER`], as in Go. The current refresh token is replaced; it is empty if
/// the user has just logged in.
pub async fn gen_access_and_refresh_tokens(
    username: &str,
    client_id: &str,
    refresh_token: &str,
) -> Result<CreatedTokens> {
    let client = schema::get_client(client_id).await.inspect_err(|e| {
        tracing::warn!("unable to get the client: client_id: {client_id} e: {e}");
    })?;
    let mut auth_request = OIDCAuthRequest::new_by_username(username, client_id);
    let provider = PROVIDER
        .get()
        .expect("the OpenID provider is not initialized");
    let request = TokenRequest::Auth(&mut auth_request);
    let tokens =
        provider.create_access_token(request, ACCESS_TOKEN_TYPE_JWT, &client, refresh_token);
    tokens.await.map_err(|e| match e {
        StorageError::Other(e) => e,
        e => Error::from_display(e),
    })
}

/// What [`verify_access_token`] knows about the owner of a token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedToken {
    pub user_id: UUserID,
    pub expire_ts: isize,
    pub client_id: String,
    pub client_type: ClientType,
    pub is_over18: bool,
}

/// An empty token belongs to the guest.
pub async fn verify_access_token(token: &str) -> Result<VerifiedToken> {
    if token.is_empty() {
        return Ok(VerifiedToken {
            user_id: guest_id(),
            expire_ts: 0,
            client_id: String::new(),
            client_type: CLIENT_TYPE_WEB.into(),
            is_over18: false,
        });
    }

    let claims = parse_access_token(token).await?;
    let user = schema::get_user_username_over18_by_username(&claims.subject).await?;
    let user = user.ok_or(ERR_INVALID_TOKEN)?;
    let client_type = if claims.client_id == WEB_CLIENT_ID {
        CLIENT_TYPE_WEB
    } else {
        CLIENT_TYPE_APP
    };
    Ok(VerifiedToken {
        user_id: user.user_id,
        expire_ts: claims.expiration.0 as isize,
        client_id: claims.client_id,
        client_type: client_type.into(),
        is_over18: user.over18,
    })
}

/// What `verifyAccessToken` returns after it has recovered from the panic.
pub(super) fn nil_pointer_error() -> Error {
    err_recover(NIL_POINTER)
}

/// Verifies the signature / expiration of the access token,
/// and checks that the token is not revoked (still exists in the token store).
///
/// Err: [`nil_pointer_error`] where Go panics.
pub(super) async fn parse_access_token(token: &str) -> Result<TokenClaims> {
    let provider = PROVIDER.get().ok_or_else(nil_pointer_error)?;
    let claims = provider.verify_access_token(token);
    let claims = claims.ok_or(ERR_INVALID_TOKEN)?;
    if claims.jwt_id.is_empty() {
        return Err(ERR_INVALID_TOKEN);
    }

    let access_token_db = match schema::get_oidc_access_token(&claims.jwt_id).await {
        Err(e) if e == ERR_NOT_FOUND => return Err(ERR_INVALID_TOKEN),
        found => found?.ok_or_else(nil_pointer_error)?,
    };
    if access_token_db.subject != claims.subject {
        return Err(ERR_INVALID_TOKEN);
    }
    Ok(claims)
}

/// Removes the access token and its refresh token from the token store.
pub async fn revoke_access_token(token_id: &str) -> Result<()> {
    let access_token_db = match schema::get_oidc_access_token(token_id).await {
        Err(e) if e == ERR_NOT_FOUND => return Ok(()),
        found => found?,
    };
    let Some(access_token_db) = access_token_db else {
        panic!("the access token {token_id:?} is stored as null");
    };
    if !access_token_db.refresh_token_id.is_empty() {
        schema::delete_oidc_refresh_token(&access_token_db.refresh_token_id).await?;
    }
    schema::delete_oidc_access_token(token_id).await
}

/// Removes the refresh token and the access token issued with it from the token store.
pub async fn revoke_refresh_token(refresh_token_id: &str) -> Result<()> {
    // An error means that it was not found or is already removed.
    let Ok(refresh_token_db) = schema::get_oidc_refresh_token(refresh_token_id).await else {
        return Ok(());
    };
    if !refresh_token_db.access_token.is_empty() {
        match schema::delete_oidc_access_token(&refresh_token_db.access_token).await {
            Err(e) if e != ERR_NOT_FOUND => return Err(e),
            _ => {}
        }
    }
    schema::delete_oidc_refresh_token(refresh_token_id).await
}

/// The user id, the username and the email of the user who logs in with a username or an email.
pub async fn login_input_to_username_email(input: &str) -> Result<(UUserID, String, String)> {
    if input.contains('@') {
        let (username, user_email) = login_get_username_by_email(input).await?;
        Ok((user_email.user_id, username, input.to_string()))
    } else {
        let user_email = login_get_email_by_username(input).await?;
        Ok((user_email.user_id, input.to_string(), user_email.email))
    }
}

pub async fn login_get_email_by_username(username: &str) -> Result<UserEmail> {
    let user_username = schema::get_user_username_by_username(username)
        .await
        .inspect_err(|e| {
            tracing::error!("unable to get user_username: username: {username} e: {e}")
        })?;
    let Some(user_username) = user_username else {
        tracing::error!("unable to get user_username (nil): username: {username}");
        return Err(ERR_NO_USERNAME);
    };
    let user_id = &user_username.user_id;
    schema::get_user_email_by_user_id(user_id)
        .await
        .inspect_err(|e| {
            tracing::error!(
                "unable to get user_email: username: {username} user_id: {user_id} e: {e}"
            );
        })?
        .ok_or(ERR_NO_EMAIL)
}

pub async fn login_get_username_by_email(email: &str) -> Result<(String, UserEmail)> {
    let Some(user_email) = schema::get_user_email_by_email(email).await? else {
        return Err(ERR_NO_EMAIL);
    };
    let user_username = schema::get_user_username_by_user_id(&user_email.user_id).await?;
    let Some(user_username) = user_username else {
        tracing::error!(
            "unable to get user_username (nil): user_id: {}",
            user_email.user_id
        );
        return Err(ERR_NO_USERNAME);
    };
    Ok((user_username.username, user_email))
}

/// `fmt.Sprintf` with a number, for the verbs `%d` and `%06d` of a config value.
pub(super) fn sprintf_int(format: &str, number: i64) -> String {
    let Some((before, rest)) = format.split_once('%') else {
        return format.to_string();
    };
    let Some((flags, after)) = rest.split_once('d') else {
        return format.to_string();
    };
    let width = flags.parse().unwrap_or(0);
    let number = if flags.starts_with('0') {
        format!("{number:0width$}")
    } else {
        format!("{number:width$}")
    };
    format!("{before}{number}{after}")
}
