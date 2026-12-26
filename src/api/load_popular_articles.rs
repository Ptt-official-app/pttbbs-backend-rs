use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, DEFAULT_DESCENDING, DEFAULT_MAX_LIST, UserInfo,
    login_required_query,
};
use crate::go_struct;
use crate::mock::{ARTICLE_LIST_RESULT, ArticleListResult_t};

pub const LOAD_POPULAR_ARTICLES_R: &str = "/articles/popular";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadPopularArticlesParams {
        pub start_idx: String => StartIdx
            json:"start_idx,omitempty" form:"start_idx,omitempty" url:"start_idx,omitempty";
        pub max: isize => Max json:"limit,omitzero" form:"limit,omitempty" url:"limit,omitempty";
        pub descending: bool => Descending
            json:"desc,omitzero" form:"desc,omitempty" url:"desc,omitempty";
    }
}

impl LoadPopularArticlesParams {
    /// `NewLoadPopularArticlesParams`
    pub fn new() -> Self {
        LoadPopularArticlesParams {
            max: DEFAULT_MAX_LIST,
            descending: DEFAULT_DESCENDING,
            ..Default::default()
        }
    }
}

pub async fn load_popular_articles_wrapper(request: ApiRequest) -> Response {
    let params = LoadPopularArticlesParams::new();
    login_required_query(load_popular_articles, params, request).await
}

/// Always the same articles, whatever the params are.
pub async fn load_popular_articles(
    _remote_addr: &str,
    _user: &UserInfo,
    _params: &LoadPopularArticlesParams,
    _c: &Context,
) -> ApiResult<ArticleListResult_t> {
    Ok(ARTICLE_LIST_RESULT.clone())
}
