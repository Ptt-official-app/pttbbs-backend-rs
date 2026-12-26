use crate::pttbbs::api::{LoadAutoCompleteBoardsParams, LoadGeneralBoardsResult};
use crate::pttbbs::bbs::{BBoardID, BoardSummary, UUserID};
use crate::pttbbs::ptttype::NBRD_BOARD;
use crate::pttbbs::types::Time4;

pub fn load_auto_complete_boards(
    _params: &LoadAutoCompleteBoardsParams,
) -> LoadGeneralBoardsResult {
    LoadGeneralBoardsResult {
        boards: vec![
            Some(BoardSummary {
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
            }),
            Some(BoardSummary {
                bboard_id: BBoardID::from("2_test2"),
                stat_attr: NBRD_BOARD,
                brdname: "test2".into(),
                real_title: b"\xb4\xfa\xb8\xd52".into(),
                board_class: b"\xb4\xfa\xb8\xd5".into(),
                board_type: b"\xa1\xb7".into(),
                bm: vec![UUserID::from("okcool2"), UUserID::from("teemo2")].into(),
                last_post_time: Time4(1_300_000_000),
                n_user: 101,
                total: 124,
                ..Default::default()
            }),
        ]
        .into(),
        next_idx: "test3".into(),
    }
}
