use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, LoadArticleCommentsParams, LoadArticleCommentsPath,
    LoadArticleCommentsResult, UserInfo, load_article_comments, path_query,
};

pub async fn load_article_comments_all_guest_wrapper(request: ApiRequest) -> Response {
    let params = LoadArticleCommentsParams::new();
    let path = LoadArticleCommentsPath::default();
    path_query(load_article_comments_all_guest, params, path, request).await
}

pub async fn load_article_comments_all_guest(
    remote_addr: &str,
    user: &UserInfo,
    params: &LoadArticleCommentsParams,
    path: &LoadArticleCommentsPath,
    c: &Context,
) -> ApiResult<LoadArticleCommentsResult> {
    let user = UserInfo::guest(user.is_over18);
    load_article_comments(remote_addr, &user, params, path, c).await
}
