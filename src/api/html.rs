use std::path::Path;

use axum::response::Response;

use super::{ApiRequest, HTML_CACHE_CONTROL_TS, process_csrf_content};
use crate::types::STATIC_DIR;

pub const ROOT_HTML_R: &str = "/";
pub const INDEX_HTML_R: &str = "/index.html";
pub const CLS_BOARDS_HTML_R: &str = "/cls/:cls_id";
pub const BOARDS_HTML_R: &str = "/boards";
pub const BOARDS_POPULAR_HTML_R: &str = "/boards/popular";
pub const BOARDS_FAVORITES_HTML_R: &str = "/user/:user_id/favorites";
pub const ARTICLES_HTML_R: &str = "/board/:bid/articles";
pub const ARTICLE_HTML_R: &str = "/board/:bid/article/:aid";
pub const CREATE_ARTICLE_HTML_R: &str = "/board/:bid/post";
pub const LOGIN_HTML_R: &str = "/login";
pub const REGISTER_HTML_R: &str = "/register";
pub const INIT_HTML_R: &str = "/init";
pub const ERR_HTML_R: &str = "/error";
pub const USER_HTML_R: &str = "/user/:user_id";
pub const USER_CHANGE_PASSWD_HTML_R: &str = "/user/:user_id/resetpassword";
pub const USER_ATTEMPT_CHANGE_EMAIL_HTML_R: &str = "/user/:user_id/attemptchangeemail";
pub const USER_CHANGE_EMAIL_HTML_R: &str = "/user/:user_id/changeemail";
pub const USER_ATTEMPT_SET_ID_EMAIL_HTML_R: &str = "/user/:user_id/attemptsetidemail";
pub const USER_SET_ID_EMAIL_HTML_R: &str = "/user/:user_id/setidemail";

async fn html(name: &'static str, request: ApiRequest) -> Response {
    let filename = Path::new(&STATIC_DIR.get()).join(name);
    let filename = filename.to_string_lossy();
    process_csrf_content(&filename, HTML_CACHE_CONTROL_TS, &request.context).await
}

pub async fn index_html_wrapper(request: ApiRequest) -> Response {
    html("home.html", request).await
}

pub async fn all_html_wrapper(request: ApiRequest) -> Response {
    html("all.html", request).await
}

pub async fn login_html_wrapper(request: ApiRequest) -> Response {
    html("login.html", request).await
}

pub async fn register_html_wrapper(request: ApiRequest) -> Response {
    html("register.html", request).await
}

pub async fn init_html_wrapper(request: ApiRequest) -> Response {
    html("init.html", request).await
}

pub async fn error_html_wrapper(request: ApiRequest) -> Response {
    html("error.html", request).await
}

pub async fn user_html_wrapper(request: ApiRequest) -> Response {
    html("user-info.html", request).await
}

pub async fn user_change_passwd_html_wrapper(request: ApiRequest) -> Response {
    html("change-passwd.html", request).await
}

pub async fn user_attempt_change_email_html_wrapper(request: ApiRequest) -> Response {
    html("attempt-change-email.html", request).await
}

pub async fn user_change_email_html_wrapper(request: ApiRequest) -> Response {
    html("change-email.html", request).await
}

pub async fn user_attempt_set_id_email_html_wrapper(request: ApiRequest) -> Response {
    html("attempt-set-id-email.html", request).await
}

pub async fn user_set_id_email_html_wrapper(request: ApiRequest) -> Response {
    html("set-id-email.html", request).await
}
