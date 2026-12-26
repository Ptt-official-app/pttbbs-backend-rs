use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, GetArticleDetailParams, GetArticleDetailPath,
    GetArticleDetailResult, UserInfo, get_article_detail, path_query,
};

pub async fn get_article_detail_all_guest_wrapper(request: ApiRequest) -> Response {
    let (params, path) = Default::default();
    path_query(get_article_detail_all_guest, params, path, request).await
}

pub async fn get_article_detail_all_guest(
    remote_addr: &str,
    user: &UserInfo,
    params: &GetArticleDetailParams,
    path: &GetArticleDetailPath,
    c: &Context,
) -> ApiResult<GetArticleDetailResult> {
    let user = UserInfo::guest(user.is_over18);
    get_article_detail(remote_addr, &user, params, path, c).await
}
