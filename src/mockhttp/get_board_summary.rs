use crate::pttbbs::api::LoadBoardSummaryParams;
use crate::pttbbs::bbs::{BBoardID, BoardSummary, UUserID};
use crate::pttbbs::ptttype::NBRD_BOARD;
use crate::pttbbs::types::Time4;

pub fn get_board_summary(_params: &LoadBoardSummaryParams) -> BoardSummary {
    BoardSummary {
        bboard_id: BBoardID::from("1_test1"),
        stat_attr: NBRD_BOARD,
        brdname: "test1".into(),
        real_title: b"\xb4\xfa\xb8\xd51".into(),
        board_class: b"\xb4\xfa\xb8\xd5".into(),
        board_type: b"\xa1\xb7".into(),
        bm: vec![UUserID::from("okcool"), UUserID::from("teemo")].into(),
        last_post_time: Time4(1_234_567_890),
        n_user: 100,
        total: 123,
        ..Default::default()
    }
}
