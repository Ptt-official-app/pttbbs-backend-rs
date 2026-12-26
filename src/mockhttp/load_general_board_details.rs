use crate::pttbbs::api::{LoadGeneralBoardDetailsParams, LoadGeneralBoardDetailsResult};
use crate::pttbbs::bbs::{BBoardID, BoardDetail, UUserID};
use crate::pttbbs::ptttype::Bid;
use crate::pttbbs::types::Time4;

pub fn load_general_board_details(
    params: Option<&LoadGeneralBoardDetailsParams>,
) -> LoadGeneralBoardDetailsResult {
    // The page after "test3" is the last one, so callers that follow next_idx terminate.
    if params.is_some_and(|params| params.start_idx == "test3") {
        return LoadGeneralBoardDetailsResult {
            boards: vec![Some(BoardDetail {
                bboard_id: BBoardID::from("3_test3"),
                brdname: "test3".into(),
                real_title: b"\xb4\xfa\xb8\xd53".into(),
                board_class: b"\xb4\xfa\xb8\xd5".into(),
                board_type: b"\xa1\xb7".into(),
                bm: vec![].into(),
                last_post_time: Time4(1_234_567_891),
                n_user: 102,
                total: 125,
                gid: Bid(3),
                bid: Bid(3),
                idx_by_name: "test3".into(),
                idx_by_class: "tPq41Q@test3".into(),
                ..Default::default()
            })]
            .into(),
            ..Default::default()
        };
    }
    LoadGeneralBoardDetailsResult {
        boards: vec![
            Some(BoardDetail {
                bboard_id: BBoardID::from("1_test1"),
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
            }),
            Some(BoardDetail {
                bboard_id: BBoardID::from("2_test2"),
                brdname: "test2".into(),
                real_title: b"\xb4\xfa\xb8\xd52".into(),
                board_class: b"\xb4\xfa\xb8\xd5".into(),
                board_type: b"\xa1\xb7".into(),
                bm: vec![UUserID::from("okcool2"), UUserID::from("teemo2")].into(),
                last_post_time: Time4(1_300_000_000),
                n_user: 101,
                total: 124,
                post_type: vec![
                    b"\xb4\xfa\xb8\xd5".into(),
                    b"\xa1\xb7".into(),
                    b"\x00\x00\x00\x00".into(),
                ]
                .into(),
                gid: Bid(3),
                bid: Bid(2),
                idx_by_name: "test2".into(),
                idx_by_class: "tPq41Q@test2".into(),
                ..Default::default()
            }),
        ]
        .into(),
        next_idx: "test3".into(),
    }
}
