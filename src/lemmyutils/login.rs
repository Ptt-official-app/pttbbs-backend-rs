use std::collections::BTreeMap;

use super::{
    ERR_INVALID_BACKEND_STATUS_CODE, LEMMY_ADMIN_TOKEN, LEMMY_ADMIN_TOKEN_NS,
    LEMMY_ADMIN_TOKEN_REFRESH_NS,
};
use crate::go_struct;
use crate::gocompat::error::Result;
use crate::types::{LEMMY_ADMIN, LEMMY_ADMIN_PASSWORD, LEMMY_PREFIX, now_nano_ts};
use crate::utils::{RequestContext, backend_post};

go_struct! {
    #[derive(Clone, PartialEq)]
    pub struct LoginParams {
        pub username_or_email: String => UsernameOrEmail json:"username_or_email";
        pub password: String => Password json:"password";
        pub stay_logged_in: bool => StayLoggedIn json:"stay_logged_in";
    }

    #[derive(Clone, PartialEq)]
    pub struct LoginResult {
        pub jwt: String => JWT json:"jwt";
        pub registration_created: bool => RegistrationCreated json:"registration_created";
        pub verify_email_sent: bool => VerifyEmailSent json:"verify_email_sent";
    }
}

/// Logs in unless the token is less than an hour old.
pub async fn try_lemmy_login(c: Option<&RequestContext>) -> Result<()> {
    let age = now_nano_ts().0 - LEMMY_ADMIN_TOKEN_NS.get().0;
    if age < LEMMY_ADMIN_TOKEN_REFRESH_NS.0 {
        return Ok(());
    }

    lemmy_login(c).await
}

pub async fn lemmy_login(c: Option<&RequestContext>) -> Result<()> {
    let url = LEMMY_PREFIX.get() + "/account/auth/login";
    let params = LoginParams {
        username_or_email: LEMMY_ADMIN.get(),
        password: LEMMY_ADMIN_PASSWORD.get(),
        stay_logged_in: true,
    };

    let (status_code, result) = backend_post(c, &url, &params, BTreeMap::new()).await;
    let result: LoginResult = result?;
    if status_code != 200 {
        return Err(ERR_INVALID_BACKEND_STATUS_CODE);
    }

    LEMMY_ADMIN_TOKEN.set(result.jwt);
    LEMMY_ADMIN_TOKEN_NS.set(now_nano_ts());
    Ok(())
}

pub(super) fn admin_headers() -> BTreeMap<String, String> {
    let authorization = format!("Bearer {}", LEMMY_ADMIN_TOKEN.get());
    BTreeMap::from([("Authorization".to_string(), authorization)])
}
