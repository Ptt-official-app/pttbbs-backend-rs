use super::login::admin_headers;
use super::{ERR_INVALID_BACKEND_STATUS_CODE, LoginResult, lemmy_login, try_lemmy_login};
use crate::go_struct;
use crate::gocompat::error::Result;
use crate::types::PTTBBS_LEMMY_PREFIX;
use crate::utils::{RequestContext, backend_post};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct GetTokenParams {
        pub username: String => Username json:"username";
    }
}

pub type GetTokenResult = LoginResult;

pub async fn try_lemmy_get_token(username: &str, c: Option<&RequestContext>) -> Result<String> {
    try_lemmy_login(c).await?;

    match lemmy_get_token(username, c).await {
        Err(e) if e == ERR_INVALID_BACKEND_STATUS_CODE => {
            lemmy_login(c).await?;
            lemmy_get_token(username, c).await
        }
        token => token,
    }
}

pub async fn lemmy_get_token(username: &str, c: Option<&RequestContext>) -> Result<String> {
    let url = PTTBBS_LEMMY_PREFIX.get() + "/pttbbs-lemmy/token";
    let params = GetTokenParams {
        username: username.to_string(),
    };

    let (status_code, result) = backend_post(c, &url, &params, admin_headers()).await;
    let result: GetTokenResult = result?;
    if status_code != 200 {
        return Err(ERR_INVALID_BACKEND_STATUS_CODE);
    }
    Ok(result.jwt)
}
