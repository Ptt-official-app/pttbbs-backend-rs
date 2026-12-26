use super::create_article_test::{rune, store_sysop_and_board};
use super::testinit::{TEST_IP, setup_test};
use super::*;
use crate::apitypes::Comment;
use crate::go_test;
use crate::pttbbs::ptttype::COMMENT_TYPE_RECOMMEND;
use crate::testutil::block_on;
use crate::types::{Rune, Time8};

#[test]
fn test_create_comment() {
    let t = go_test!("TestCreateComment");
    let _state = setup_test();
    block_on(store_sysop_and_board("testBoardSummaryWhoAmI_b"));

    t.run_async("", async {
        let user = UserInfo::new("SYSOP".into(), true);
        let params = CreateCommentParams {
            comment_type: COMMENT_TYPE_RECOMMEND,
            ..Default::default()
        };
        let path = CreateCommentPath {
            fboard_id: "WhoAmI".into(),
            farticle_id: "M.1607937174.A.082".into(),
        };
        let got = create_comment(TEST_IP, &user, &params, &path, &Context::default()).await;
        let mut got = got.unwrap();
        // These come from the time of the test.
        got.sort_time = Time8(1622139048);
        got.comment_id = "FoL-3rSuO0A:PlQBjivX5w0hPmg3SIsGjw".into();
        got.idx = "1622139048149857000@FofoE7wzVug:PlQBjivX5w0hPmg3SIsGjw".into();

        let bytes = b"test123                                                  ";
        let text = Rune {
            big5: bytes.into(),
            dbcs: bytes.into(),
            ..rune("test123")
        };
        let want = Comment {
            fboard_id: "WhoAmI".into(),
            farticle_id: "M.1607937174.A.082".into(),
            the_type: COMMENT_TYPE_RECOMMEND,
            owner: "SYSOP".into(),
            comment_id: "FoL-3rSuO0A:PlQBjivX5w0hPmg3SIsGjw".into(),
            create_time: Time8(1607937324),
            sort_time: Time8(1622139048),
            content: vec![vec![Some(text)].into()].into(),
            idx: "1622139048149857000@FofoE7wzVug:PlQBjivX5w0hPmg3SIsGjw".into(),

            token_user: "SYSOP".into(),
            ..Default::default()
        };
        assert_eq!(got, want);
    });
}
