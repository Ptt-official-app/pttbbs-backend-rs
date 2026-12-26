use crate::pttbbs::api::{LoadBoardsByBidsParams, LoadBoardsByBidsResult};
use crate::pttbbs::bbs::{BBoardID, BoardSummary, UUserID};
use crate::pttbbs::ptttype::{Bid, NBRD_BOARD, NBRD_FAV};
use crate::pttbbs::types::Time4;

pub fn load_boards_by_bids(params: &LoadBoardsByBidsParams) -> LoadBoardsByBidsResult {
    LoadBoardsByBidsResult {
        boards: params.bids.iter().map(|bid| board(*bid)).collect(),
    }
}

fn board(bid: Bid) -> Option<BoardSummary> {
    Some(match bid.0 {
        10 => BoardSummary {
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
        },
        9 => BoardSummary {
            bboard_id: BBoardID::from("9_test9"),
            stat_attr: NBRD_BOARD,
            brdname: "test9".into(),
            real_title: b"\xb4\xfa\xb8\xd59".into(),
            board_class: b"\xb4\xfa\xb8\xd5".into(),
            board_type: b"\xa1\xb7".into(),
            bm: vec![UUserID::from("okcool"), UUserID::from("teemo")].into(),
            last_post_time: Time4(1_234_567_890),
            n_user: 100,
            total: 123,
            gid: Bid(3),
            bid: Bid(9),
            idx_by_name: "test9".into(),
            idx_by_class: "tPq41Q@test1".into(),
            ..Default::default()
        },
        8 => BoardSummary {
            bboard_id: BBoardID::from("8_test8"),
            stat_attr: NBRD_BOARD,
            brdname: "test8".into(),
            real_title: b"\xb4\xfa\xb8\xd58".into(),
            board_class: b"\xb4\xfa\xb8\xd5".into(),
            board_type: b"\xa1\xb7".into(),
            bm: vec![UUserID::from("okcool2"), UUserID::from("teemo2")].into(),
            last_post_time: Time4(1_300_000_000),
            n_user: 101,
            total: 124,
            gid: Bid(3),
            bid: Bid(8),
            idx_by_class: "tPq41Q@test2".into(),
            ..Default::default()
        },
        1 => BoardSummary {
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
            gid: Bid(3),
            bid: Bid(1),
            idx_by_name: "test1".into(),
            idx_by_class: "tPq41Q@test1".into(),
            ..Default::default()
        },
        2 => BoardSummary {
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
            gid: Bid(3),
            bid: Bid(2),
            idx_by_name: "test2".into(),
            idx_by_class: "tPq41Q@test2".into(),
            ..Default::default()
        },

        _ => return None,
    })
}
