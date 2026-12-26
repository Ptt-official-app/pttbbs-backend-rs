use std::fmt;

use axum::response::Response;

use super::{
    ApiRequest, ApiResult, ClientInfo, Context, ERR_INVALID_PARAMS, ERR_LOGIN_FAILED,
    ERR_TOO_MANY_ATTEMPTS, Failure, OrFail, UserInfo, check_2fa_token, form_json,
    gen_access_and_refresh_tokens, login_input_to_username_email, set_token_to_cookie,
};
use crate::db::ERR_RDB_ALREADY_EXISTS;
use crate::go_struct;
use crate::gocompat::Duration;
use crate::oidcop::auth_callback_url;
use crate::schema::{
    get_oidc_auth_request_by_request_id, incr_2fa_attempt, set_auth_request_is_auth,
};
use crate::types::{
    EXPIRE_ATTEMPT_LOGIN_EMAIL_TS_DURATION, MAX_2FA_ATTEMPT, NanoTS,
    REFRESH_TOKEN_EXPIRE_TS_DURATION, WEB_CLIENT_ID, now_nano_ts,
};

pub const LOGIN_R: &str = "/account/login";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct LoginParams {
        pub client_id: String => ClientID json:"client_id" form:"client_id";
        pub client_secret: String => ClientSecret json:"client_secret" form:"client_secret";

        /// Can be a username or an e-mail address.
        pub input: String => Input json:"input" form:"input";

        pub verify_code: String => VerifyCode json:"verify_code" form:"verify_code";

        /// The OIDC auth request to complete. It must come from the request that carries the
        /// verify code: a value stored by the unauthenticated attemptlogin would let anyone bind
        /// the victim's code to their own auth request.
        pub oidc_id: String => OIDCID json:"oidc_id" form:"oidc_id";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct LoginResult {
        pub username: String => Username json:"username";
        pub access_token: String => AccessToken json:"access_token";
        pub token_type: String => TokenType json:"token_type";
        pub refresh_token: String => RefreshToken json:"refresh_token";
        pub access_expire_ts: u64 => AccessExpireTS json:"access_expire";
        pub refresh_expire_ts: u64 => RefreshExpireTS json:"refresh_expire";
        pub redirect_uri: String => RedirectURI json:"redirect_uri";
    }
}

/// Written to the log when it is dropped, so that no way out of the login is missed.
struct LoginLog {
    client_info: ClientInfo,
    login_id: String,
    login_time: NanoTS,
    login_ip: String,
    is_success: bool,
}

impl fmt::Display for LoginLog {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let success = if self.is_success {
            "\x1b[97;42mSuccess\x1b[0m"
        } else {
            "\x1b[97;41mFail\x1b[0m"
        };
        write!(
            f,
            "ID: {} login {success} from {} at {} Client: {{{} {}}}",
            self.login_id,
            self.login_ip,
            self.login_time.to_time().format_rfc3339_nano(),
            self.client_info.client_id,
            self.client_info.client_type.0,
        )
    }
}

impl Drop for LoginLog {
    fn drop(&mut self) {
        tracing::info!("{self}");
    }
}

pub async fn login_wrapper(request: ApiRequest) -> Response {
    form_json(login, LoginParams::default(), request).await
}

pub async fn login(
    remote_addr: &str,
    _user: &UserInfo,
    params: &LoginParams,
    c: &Context,
) -> ApiResult<LoginResult> {
    let mut login_log = LoginLog {
        client_info: ClientInfo {
            client_id: params.client_id.clone(),
            ..Default::default()
        },
        login_id: params.input.clone(),
        login_time: now_nano_ts(),
        login_ip: remote_addr.to_string(),
        is_success: false,
    };

    // All lookup and verification failures return the same error, so the response does not reveal
    // whether the username or the e-mail address exists.
    let (user_id, username, _) = match login_input_to_username_email(&params.input).await {
        Ok(found) => found,
        Err(e) => {
            let input = &params.input;
            tracing::warn!("api.Login: unable to loginInputToUsernameEmail: input: {input} e: {e}");
            return Err(if is_too_many_unknown_login_attempts(input).await {
                Failure::new(429, ERR_TOO_MANY_ATTEMPTS)
            } else {
                Failure::new(401, ERR_LOGIN_FAILED)
            });
        }
    };

    let oidc_id = &params.oidc_id;
    if !oidc_id.is_empty() {
        // fail before check_2fa_token, so a wrong oidc_id does not consume the code.
        get_oidc_auth_request_by_request_id(oidc_id)
            .await
            .map_err(|_| Failure::new(400, ERR_INVALID_PARAMS))?;
    }

    match check_2fa_token(&user_id, &params.verify_code).await {
        Ok(()) => {}
        Err(e) if e == ERR_TOO_MANY_ATTEMPTS => return Err(Failure::new(429, e)),
        Err(e) => {
            tracing::warn!("api.Login: unable to check2FAToken: userID: {user_id} e: {e}");
            return Err(Failure::new(401, ERR_LOGIN_FAILED));
        }
    }

    if !oidc_id.is_empty() {
        let callback_secret = match set_auth_request_is_auth(oidc_id, &username).await {
            Err(e) if e == ERR_RDB_ALREADY_EXISTS => {
                return Err(Failure::new(400, ERR_INVALID_PARAMS));
            }
            callback_secret => callback_secret.or_fail(500)?,
        };
        let redirect_uri = auth_callback_url(oidc_id, &callback_secret);
        login_log.is_success = true;
        return Ok(LoginResult::new(
            &username,
            "",
            "",
            Duration(0),
            redirect_uri,
        ));
    }

    let tokens = gen_access_and_refresh_tokens(&username, WEB_CLIENT_ID, "");
    let tokens = tokens.await.or_fail(500)?;
    login_log.is_success = true;

    set_token_to_cookie(c, &tokens.access_token, &tokens.refresh_token);
    Ok(LoginResult::new(
        &username,
        &tokens.access_token,
        &tokens.refresh_token,
        tokens.validity,
        String::new(),
    ))
}

impl LoginResult {
    pub fn new(
        username: &str,
        access_token: &str,
        refresh_token: &str,
        expire_ts: Duration,
        redirect_uri: String,
    ) -> Self {
        let to_seconds = |duration: Duration| (duration.0 / Duration::SECOND.0) as u64;
        let refresh_expire_ts = if refresh_token.is_empty() {
            0
        } else {
            to_seconds(REFRESH_TOKEN_EXPIRE_TS_DURATION.get())
        };
        LoginResult {
            username: username.to_string(),
            token_type: "bearer".to_string(),
            access_token: access_token.to_string(),
            access_expire_ts: to_seconds(expire_ts),
            refresh_token: refresh_token.to_string(),
            refresh_expire_ts,
            redirect_uri,
        }
    }
}

/// Counts a login attempt for an input that matches no account, the same way `check_2fa_token`
/// counts attempts for an existing account, so a 429 after `MAX_2FA_ATTEMPT` tries does not reveal
/// whether the account exists.
async fn is_too_many_unknown_login_attempts(input: &str) -> bool {
    let window = EXPIRE_ATTEMPT_LOGIN_EMAIL_TS_DURATION.get();
    let attempts = incr_2fa_attempt(&input.into(), window).await;
    attempts.is_ok_and(|attempts| attempts > MAX_2FA_ATTEMPT.get())
}
