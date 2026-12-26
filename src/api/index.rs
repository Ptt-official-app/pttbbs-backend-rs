use axum::response::Response;

use super::{ApiRequest, ApiResult, Context, UserInfo, query};
use crate::go_struct;

pub const INDEX_R: &str = "/";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct IndexParams {
        pub r#in: isize => In json:"in,omitzero" form:"in,omitempty" url:"in,omitempty";
    }

    /// `Data` is any value in Go, but only gets the params.
    #[derive(Debug, Clone, PartialEq)]
    pub struct IndexResult {
        pub data: IndexParams => Data json:"data,omitempty";
    }
}

pub async fn index_wrapper(request: ApiRequest) -> Response {
    query(index, IndexParams::default(), request).await
}

pub async fn index(
    _remote_addr: &str,
    _user: &UserInfo,
    params: &IndexParams,
    _c: &Context,
) -> ApiResult<IndexResult> {
    Ok(IndexResult {
        data: params.clone(),
    })
}
