use super::testinit::{
    TEST_IP, TestResponse, deserialize_user_detail_and_update_db_for_test, setup_test,
};
use super::*;
use crate::apitypes::BoardDetail;
use crate::go_test;
use crate::testutil::block_on;
use crate::testutil::fixture::api_var;
use crate::types::NanoTS;
use crate::types::Time8;

/// Stores the users, and the boards of the mock.
pub async fn store_users_and_test1() {
    for (user_b, update_nano_ts) in [
        ("testUserSYSOP_b", 123456890000000000),
        ("testUserChhsiao123_b", 123456891000000000),
    ] {
        let user_b = api_var(user_b);
        deserialize_user_detail_and_update_db_for_test(&user_b, NanoTS(update_nano_ts)).await;
    }
    let user = UserInfo::new("SYSOP".into(), true);
    let params = LoadAutoCompleteBoardsParams::new();
    load_auto_complete_boards("", &user, &params, &Context::default())
        .await
        .unwrap();
}

#[test]
fn test_get_board_detail() {
    let t = go_test!("TestGetBoardDetail");
    let _state = setup_test();
    block_on(store_users_and_test1());

    let everything = BoardDetail {
        fboard_id: "test1".into(),
        brdname: "test1".into(),
        title: "測試1".into(),
        board_type: "◎".into(),
        category: "測試".into(),
        n_user: 100,
        bms: vec!["okcool".into(), "teemo".into()].into(),
        total: 123,

        last_post_time: Time8(1234567890),

        token_user: "SYSOP".into(),
        ..Default::default()
    };
    let two_fields = BoardDetail {
        fboard_id: "test1".into(),
        title: "測試1".into(),
        bms: vec!["okcool".into(), "teemo".into()].into(),

        token_user: "SYSOP".into(),
        ..Default::default()
    };
    for (fields, want) in [("", everything), ("bms,title", two_fields)] {
        t.run_async("", async {
            let user = UserInfo::new("SYSOP".into(), true);
            let params = GetBoardDetailParams {
                fields: fields.into(),
            };
            let path = GetBoardDetailPath {
                fboard_id: "test1".into(),
            };
            let got = get_board_detail(TEST_IP, &user, &params, &path, &Context::default()).await;
            assert_eq!(got, Ok(Some(want)));
        });
    }
}

#[test]
fn a_board_that_has_disappeared_is_null() {
    let c = Context::default();
    let user_id = "SYSOP".into();
    let detail = Ok(get_board_detail::to_result(None, &user_id));
    let summary = Ok(get_board_summary_all_guest::to_result(None, &user_id));
    for response in [
        process_result(&c, detail, &user_id),
        process_result(&c, summary, &user_id),
    ] {
        let response = block_on(TestResponse::read(response));
        assert_eq!((response.status.as_u16(), &*response.body), (200, "null"));
    }
}
