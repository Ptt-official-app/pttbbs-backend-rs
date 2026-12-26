use std::collections::{BTreeMap, HashMap};

use super::{ApiResult, Context, ERR_ALREADY_EXISTS, OrFailWithStatus};
use crate::gocompat::error::Result;
use crate::pttbbs::api::{
    EmailTokenContext, GET_EMAIL_TOKEN_INFO_R, GetEmailTokenInfoParams, GetEmailTokenInfoResult,
};
use crate::pttbbs::bbs::UUserID;
use crate::schema::{
    UserDetail, get_user_email_by_email, get_user_id_email_by_email, update_user_detail,
};
use crate::types::{EMAIL_TOKEN_NAME, NanoTS, URL_PREFIX, now_nano_ts};
use crate::utils::{backend_post, merge_url, send_email};

pub async fn deserialize_user_detail_and_update_db_guest(
    update_nano_ts: NanoTS,
) -> Result<UserDetail> {
    let user_detail = UserDetail::new_guest(update_nano_ts);
    update_user_detail(&user_detail).await?;
    Ok(user_detail)
}

pub async fn serialize_email_token_and_email(
    email: &str,
    title: &str,
    user_id: &UUserID,
    token: &str,
    url_template: &str,
    content_template: &str,
) -> Result<()> {
    let content = serialize_email_token(email, user_id, token, url_template, content_template);
    send_email(&[email], title, &content).await
}

pub fn serialize_email_token(
    email: &str,
    user_id: &UUserID,
    token: &str,
    url_template: &str,
    content_template: &str,
) -> String {
    let url_map = HashMap::from([("user_id", user_id.0.clone())]);
    let path = merge_url(&url_map, url_template);
    let prefix = URL_PREFIX.get();
    let token_name = EMAIL_TOKEN_NAME.get();
    let url = format!("{prefix}{path}?{token_name}={token}");

    content_template
        .replace("__USER__", &user_id.0)
        .replace("__URL__", &url)
        .replace("__EMAIL__", email)
}

pub async fn check_unique_id_email(email: &str) -> Result<()> {
    match get_user_id_email_by_email(email, now_nano_ts()).await? {
        Some(_) => Err(ERR_ALREADY_EXISTS),
        None => Ok(()),
    }
}

pub async fn check_unique_email(email: &str) -> Result<()> {
    match get_user_email_by_email(email).await? {
        Some(_) => Err(ERR_ALREADY_EXISTS),
        None => Ok(()),
    }
}

/// The user, the e-mail and the client that the token was made for.
pub async fn get_email_token_info(
    jwt: &str,
    context: EmailTokenContext,
    c: &Context,
) -> ApiResult<GetEmailTokenInfoResult> {
    let params = GetEmailTokenInfoParams {
        jwt: jwt.to_string(),
        context,
    };
    backend_post(
        c.request(),
        GET_EMAIL_TOKEN_INFO_R,
        &params,
        BTreeMap::new(),
    )
    .await
    .or_fail_with_status()
}
