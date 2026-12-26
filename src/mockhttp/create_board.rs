use crate::pttbbs::api::CreateBoardParams;
use crate::pttbbs::bbs::{BBoardID, BoardSummary, UUserID};
use crate::pttbbs::ptttype::{Bid, NBRD_BOARD};

pub fn create_board(_params: &CreateBoardParams) -> BoardSummary {
    BoardSummary {
        bid: Bid(13),
        gid: Bid(2),
        bboard_id: BBoardID::from("13_test3"),
        stat_attr: NBRD_BOARD,
        brdname: "test3".into(),
        real_title: b"\xb4\xfa\xb8\xd51".into(),
        board_class: b"\xb4\xfa\xb8\xd5".into(),
        board_type: b"\xa1\xb7".into(),
        bm: vec![UUserID::from("okcool"), UUserID::from("teemo")].into(),
        ..Default::default()
    }
}
