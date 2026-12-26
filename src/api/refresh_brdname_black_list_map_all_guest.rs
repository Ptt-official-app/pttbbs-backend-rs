use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, ERR_INVALID_REMOTE_ADDR, Failure, NoParams, OrFail, UserInfo,
    is_local_remote_addr, query, refresh_brdname_black_list_map,
};
use crate::go_struct;

pub const REFRESH_BRDNAME_BLACK_LIST_MAP_R: &str = "/boards/refresh-black-list";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct RefreshBrdnameBlackListMapResult {
        pub total: isize => Total json:"total";
    }
}

pub async fn refresh_brdname_black_list_map_all_guest_wrapper(request: ApiRequest) -> Response {
    query(
        refresh_brdname_black_list_map_all_guest,
        NoParams {},
        request,
    )
    .await
}

pub async fn refresh_brdname_black_list_map_all_guest(
    remote_addr: &str,
    _user: &UserInfo,
    _params: &NoParams,
    _c: &Context,
) -> ApiResult<RefreshBrdnameBlackListMapResult> {
    if !is_local_remote_addr(remote_addr) {
        return Err(Failure::new(403, ERR_INVALID_REMOTE_ADDR));
    }

    let n_boards = refresh_brdname_black_list_map().or_fail(500)?;
    Ok(RefreshBrdnameBlackListMapResult {
        total: n_boards as isize,
    })
}
