use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, LoadGeneralArticlesParams, LoadGeneralArticlesPath,
    LoadGeneralArticlesResult, UserInfo, load_general_articles, path_query,
};

pub async fn load_general_articles_all_guest_wrapper(request: ApiRequest) -> Response {
    let params = LoadGeneralArticlesParams::new();
    let path = LoadGeneralArticlesPath::default();
    path_query(load_general_articles_all_guest, params, path, request).await
}

pub async fn load_general_articles_all_guest(
    remote_addr: &str,
    user: &UserInfo,
    params: &LoadGeneralArticlesParams,
    path: &LoadGeneralArticlesPath,
    c: &Context,
) -> ApiResult<LoadGeneralArticlesResult> {
    let user = UserInfo::guest(user.is_over18);
    load_general_articles(remote_addr, &user, params, path, c).await
}
