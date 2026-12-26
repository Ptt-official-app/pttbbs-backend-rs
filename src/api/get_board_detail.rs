use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, OrFail, UserInfo, login_required_path_query,
    to_readable_board_id,
};
use crate::apitypes::{self, BOARD_DETAIL_FIELD_MAP, FBoardID};
use crate::go_struct;
use crate::gocompat::Map;
use crate::pttbbs::bbs::UUserID;
use crate::schema;

pub const GET_BOARD_DETAIL_R: &str = "/board/:bid";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct GetBoardDetailParams {
        pub fields: String => Fields json:"fields,omitempty" form:"fields,omitempty" uri:"fields,omitempty";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct GetBoardDetailPath {
        pub fboard_id: FBoardID => FBoardID uri:"bid";
    }
}

/// None when the board disappears after the user was found to be allowed to read it.
pub type GetBoardDetailResult = Option<apitypes::BoardDetail>;

pub async fn get_board_detail_wrapper(request: ApiRequest) -> Response {
    let (params, path) = Default::default();
    login_required_path_query(get_board_detail, params, path, request).await
}

pub async fn get_board_detail(
    _remote_addr: &str,
    user: &UserInfo,
    params: &GetBoardDetailParams,
    path: &GetBoardDetailPath,
    _c: &Context,
) -> ApiResult<GetBoardDetailResult> {
    let board_id = to_readable_board_id(user, &path.fboard_id).await?;

    let field_map = (!params.fields.is_empty()).then(|| field_map(&params.fields));
    let board_detail_db = schema::get_board_detail(&board_id, field_map.as_ref());
    let board_detail_db = board_detail_db.await.or_fail(500)?;
    Ok(to_result(board_detail_db, &user.user_id))
}

pub(super) fn to_result(
    board_detail_db: Option<schema::BoardDetail>,
    user_id: &UUserID,
) -> GetBoardDetailResult {
    let board_detail_db = board_detail_db?;
    Some(apitypes::BoardDetail::new(&board_detail_db, "", user_id))
}

/// The columns of the fields. The handler always needs the id of the board.
fn field_map(fields: &str) -> Map<String, bool> {
    let to_column = |field: &str| {
        let mut renamed = BOARD_DETAIL_FIELD_MAP.iter();
        let renamed = renamed.find(|(name, _)| *name == field);
        renamed.map_or(field, |(_, column)| column).to_string()
    };
    let columns = fields.split(',').map(to_column);
    let columns = columns.chain([schema::BOARD_BBOARD_ID_B.to_string()]);
    columns.map(|column| (column, true)).collect()
}
