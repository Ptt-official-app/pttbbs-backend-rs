use crate::gocompat::Slice;
use crate::pttbbs::api::{LoadFullClassBoardsParams, LoadFullClassBoardsResult};
use crate::pttbbs::bbs::{BBoardID, BoardSummary, UUserID};
use crate::pttbbs::ptttype::{BRD_GROUPBOARD, Bid, NBRD_BOARD};
use crate::pttbbs::types::Time4;

pub fn load_full_class_boards(params: &LoadFullClassBoardsParams) -> LoadFullClassBoardsResult {
    let boards = if params.start_bid == Bid(1) {
        vec![Some(BoardSummary {
            bboard_id: BBoardID::from("3_3.........."),
            brd_attr: BRD_GROUPBOARD,
            stat_attr: NBRD_BOARD,
            brdname: "3..........".into(),
            real_title:
                b"\xa5\xab\xa5\xc1\xbcs\xb3\xf5     \xb3\xf8\xa7i  \xaf\xb8\xaa\xf8  \xa3\xad\xa1I"
                    .into(),
            board_class: b"....".into(),
            board_type: b"\xa3U".into(),
            bm: vec![UUserID::from("okcool"), UUserID::from("teemo")].into(),
            last_post_time: Time4(1_234_567_890),
            gid: Bid(1),
            bid: Bid(3),
            idx_by_name: "3..........".into(),
            idx_by_class: "....@3..........".into(),
            ..Default::default()
        })]
        .into()
    } else {
        Slice::nil()
    };
    LoadFullClassBoardsResult {
        boards,
        ..Default::default()
    }
}
