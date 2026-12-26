use std::collections::{BTreeMap, HashMap};

use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, OrFail, OrFailWithStatus, UserInfo,
    check_user_board_perm_creatable, deserialize_user_boards_and_update_db,
    login_required_path_json,
};
use crate::apitypes::{self, UserBoardInfo};
use crate::go_struct;
use crate::gocompat::Slice;
use crate::pttbbs::api as pttbbsapi;
use crate::pttbbs::bbs::{self, UUserID};
use crate::pttbbs::ptttype::{Bid, BrdAttr, ChessCode, NBRD_BOARD, PERM};
use crate::types::{now_nano_ts, utf8_to_big5};
use crate::utils::{backend_post, merge_url};

pub const CREATE_BOARD_R: &str = "/class/:cls/board";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct CreateBoardParams {
        pub brdname: String => Brdname json:"brdname" form:"brdname" url:"brdname";
        pub brd_class: String => BrdClass json:"class" form:"class" url:"class";
        pub brd_title: String => BrdTitle json:"title" form:"title" url:"title";
        pub bms: Slice<UUserID> => BMs json:"bms,omitempty" form:"bms,omitempty" url:"bms,omitempty";
        pub brd_attr: BrdAttr => BrdAttr json:"brdattr,omitzero" form:"brdattr,omitempty" url:"brdattr,omitempty";
        pub level: PERM => Level json:"level,omitzero" form:"level,omitempty" url:"level,omitempty";
        pub chess_country: ChessCode => ChessCountry json:"chess_country,omitzero" form:"chess_country,omitempty" url:"chess_country,omitempty";
        pub is_group: bool => IsGroup json:"is_group,omitzero" form:"is_group,omitempty" url:"is_group,omitempty";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct CreateBoardPath {
        pub cls_bid: Bid => ClsBid uri:"cls" binding:"required";
    }
}

pub type CreateBoardResult = apitypes::BoardSummary;

pub async fn create_board_wrapper(request: ApiRequest) -> Response {
    let (params, path) = Default::default();
    login_required_path_json(create_board, params, path, request).await
}

pub async fn create_board(
    _remote_addr: &str,
    user: &UserInfo,
    params: &CreateBoardParams,
    path: &CreateBoardPath,
    c: &Context,
) -> ApiResult<CreateBoardResult> {
    check_user_board_perm_creatable(user).await.or_fail(403)?;

    // backend
    let params_b = pttbbsapi::CreateBoardParams {
        brdname: params.brdname.clone(),
        brd_class: utf8_to_big5(&params.brd_class),
        brd_title: utf8_to_big5(&params.brd_title),
        bms: params.bms.clone(),
        brd_attr: params.brd_attr,
        level: params.level,
        chess_country: params.chess_country,
        is_group: params.is_group,
    };
    let url_map = HashMap::from([("cls", path.cls_bid.0.to_string())]);
    let url = merge_url(&url_map, pttbbsapi::CREATE_BOARD_R);
    let result_b = backend_post(c.request(), &url, &params_b, BTreeMap::new()).await;
    let result_b: bbs::BoardSummary = result_b.or_fail_with_status()?;

    // update to db
    let the_list_b = [Some(result_b)];
    let user_id = &user.user_id;
    let boards = deserialize_user_boards_and_update_db(user_id, &the_list_b, now_nano_ts());
    let (board_summaries_db, _) = boards.await.or_fail(500)?;

    let board_summary_db = &board_summaries_db[0];
    let user_board_info = UserBoardInfo {
        stat: NBRD_BOARD,
        read: true,
        ..Default::default()
    };
    Ok(apitypes::BoardSummary::new(
        board_summary_db,
        "",
        &user_board_info,
        user_id,
    ))
}
