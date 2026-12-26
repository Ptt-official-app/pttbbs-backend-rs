use crate::pttbbs::api::{LoadGeneralBoardsParams, LoadGeneralBoardsResult};
use crate::pttbbs::bbs::{BBoardID, BoardSummary, UUserID};
use crate::pttbbs::ptttype::{Bid, NBRD_BOARD, NBRD_FAV};
use crate::pttbbs::types::Time4;

pub fn load_general_boards_by_class(params: &LoadGeneralBoardsParams) -> LoadGeneralBoardsResult {
    if params.start_idx == "vFSt-Q@WhoAmI" {
        return LoadGeneralBoardsResult {
            boards: vec![Some(BoardSummary {
                gid: Bid(5),
                bid: Bid(10),
                bboard_id: BBoardID::from("10_WhoAmI"),
                stat_attr: NBRD_FAV,
                brdname: "WhoAmI".into(),
                board_class: b"\xbcT\xad\xf9".into(),
                real_title: b"\xa8\xfe\xa8\xfe\xa1A\xb2q\xb2q\xa7\xda\xacO\xbd\xd6\xa1I".into(),
                board_type: b"\xa1\xb7".into(),
                bm: vec![].into(),
                idx_by_name: "WhoAmI".into(),
                idx_by_class: "vFSt-Q@WhoAmI".into(),
                ..Default::default()
            })]
            .into(),
            ..Default::default()
        };
    }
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
        next_idx: "vFSt-Q@test3".into(),
    }
}
