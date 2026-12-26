use super::board_summary_test::users;
use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::mockhttp::load_general_board_details;
use crate::pttbbs::ptttype::Bid;
use crate::testutil::block_on;
use crate::types::{NanoTS, now_nano_ts};

#[test]
fn test_update_board_details() {
    let t = go_test!("TestUpdateBoardDetails");
    let _state = setup_test();

    let update_nano_ts = now_nano_ts();
    let board_details0 = block_on(async {
        let mut details = Vec::new();
        for each in load_general_board_details(None).boards {
            details.push(BoardDetail::new(&each.unwrap(), update_nano_ts).await);
        }
        details
    });
    let default_post_type = [
        "問題", "建議", "討論", "心得", "閒聊", "請益", "情報", "公告",
    ];
    let expected = BoardDetail {
        bboard_id: "1_test1".into(),
        brdname: "test1".into(),
        title: "測試1".into(),
        board_type: "◎".into(),
        category: "測試".into(),
        bms: users(["okcool", "teemo"]),
        total: 123,
        n_user: 100,
        last_post_time: NanoTS(1234567890000000000),
        post_type: default_post_type.map(String::from).into_iter().collect(),
        update_nano_ts,
        gid: Bid(3),
        bid: Bid(1),
        idx_by_name: "test1".into(),
        idx_by_class: "tPq41Q@test1".into(),
        ..Default::default()
    };

    t.run_async("", async {
        let result = update_board_details(&board_details0, update_nano_ts).await;
        assert_eq!(result, Ok(()));
        let got = get_board_detail(&"1_test1".into(), None).await;
        assert_eq!(got, Ok(Some(expected)));
    });
}
