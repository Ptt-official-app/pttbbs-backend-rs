use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, LoadBottomArticlesPath, LoadBottomArticlesResult, NoParams,
    UserInfo, load_bottom_articles, path_query,
};

pub async fn load_bottom_articles_all_guest_wrapper(request: ApiRequest) -> Response {
    let (params, path) = Default::default();
    path_query(load_bottom_articles_all_guest, params, path, request).await
}

pub async fn load_bottom_articles_all_guest(
    remote_addr: &str,
    user: &UserInfo,
    params: &NoParams,
    path: &LoadBottomArticlesPath,
    c: &Context,
) -> ApiResult<LoadBottomArticlesResult> {
    let user = UserInfo::guest(user.is_over18);
    load_bottom_articles(remote_addr, &user, params, path, c).await
}
