use super::create_article_test::rune;
use super::testinit::{TEST_IP, setup_test};
use super::*;
use crate::apitypes::{ArticleSummary, Comment};
use crate::go_test;
use crate::pttbbs::ptttype::{COMMENT_TYPE_FORWARD, SUBJECT_FORWARD};
use crate::testutil::block_on;
use crate::testutil::fixture::api_var;
use crate::types::{NanoTS, Rune, Time8};

#[test]
fn test_cross_post() {
    let t = go_test!("TestCrossPost");
    let _state = setup_test();
    block_on(async {
        let boards = [
            api_var("testBoardSummaryWhoAmI_b"),
            api_var("testBoardSummarySYSOP_b"),
        ];
        let update_nano_ts = NanoTS(123456890000000000);
        let user_id = "SYSOP".into();
        let stored = deserialize_user_boards_and_update_db(&user_id, &boards, update_nano_ts);
        stored.await.unwrap();
    });

    t.run_async("", async {
        let user = UserInfo::new("SYSOP".into(), true);
        let params = CrossPostParams {
            x_board_id: "WhoAmI".into(),
        };
        let path = CrossPostPath {
            fboard_id: "SYSOP".into(),
            farticle_id: "M.1608386280.A.BC9".into(),
        };
        let got = cross_post(TEST_IP, &user, &params, &path, &Context::default()).await;
        let mut got = got.unwrap();
        let comment = got.comment.as_mut().unwrap();
        comment.comment_id = Default::default();
        comment.sort_time = Default::default();
        comment.idx = Default::default();

        let forwarded = Rune {
            big5: b"WhoAmI".into(),
            dbcs: b"WhoAmI".into(),
            ..rune("WhoAmI")
        };
        let want = CrossPostResult {
            article: Some(ArticleSummary {
                fboard_id: "WhoAmI".into(),
                article_id: "M.1607937174.A.081".into(),
                create_time: Time8(1607937174),
                mtime: Time8(1607937100),
                owner: "SYSOP".into(),
                title: "this is a test".into(),
                class: "轉".into(),
                url: "http://localhost:5173/board/WhoAmI/article/M.1607937174.A.081".into(),
                subject_type: SUBJECT_FORWARD,
                ..Default::default()
            }),

            comment: Some(Comment {
                fboard_id: "SYSOP".into(),
                farticle_id: "M.1608386280.A.BC9".into(),
                the_type: COMMENT_TYPE_FORWARD,
                create_time: Time8(1607937174),
                owner: "SYSOP".into(),
                content: vec![vec![Some(forwarded)].into()].into(),
                ..Default::default()
            }),

            token_user: "SYSOP".into(),
        };
        assert_eq!(got, want);
    });
}
