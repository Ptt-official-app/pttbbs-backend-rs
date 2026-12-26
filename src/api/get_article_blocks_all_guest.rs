use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, GetArticleBlocksParams, GetArticleBlocksPath,
    GetArticleBlocksResult, UserInfo, get_article_blocks, path_query,
};

pub async fn get_article_blocks_all_guest_wrapper(request: ApiRequest) -> Response {
    let params = GetArticleBlocksParams::new();
    let path = GetArticleBlocksPath::default();
    path_query(get_article_blocks_all_guest, params, path, request).await
}

pub async fn get_article_blocks_all_guest(
    remote_addr: &str,
    user: &UserInfo,
    params: &GetArticleBlocksParams,
    path: &GetArticleBlocksPath,
    c: &Context,
) -> ApiResult<GetArticleBlocksResult> {
    let user = UserInfo::guest(user.is_over18);
    get_article_blocks(remote_addr, &user, params, path, c).await
}
