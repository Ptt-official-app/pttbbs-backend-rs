use super::create_article_test::{
    create_test_article, lines_of, rune, store_sysop_and_board, two_runes,
};
use super::testinit::{TEST_IP, setup_test};
use super::*;
use crate::go_test;
use crate::gocompat::Slice;
use crate::testutil::block_on;
use crate::types::{Rune, Time8};

#[test]
fn test_edit_article_detail() {
    let t = go_test!("TestEditArticleDetail");
    let _state = setup_test();
    let created = block_on(async {
        store_sysop_and_board("testBoardSummaryWhoAmI_b").await;
        create_test_article("WhoAmI", two_runes()).await
    });

    t.run_async("", async {
        let user = UserInfo::new("SYSOP".into(), true);
        let params = EditArticleParams {
            content: lines_of(&["測試2", "測試3"]),
            ..Default::default()
        };
        let path = EditArticlePath {
            fboard_id: "WhoAmI".into(),
            farticle_id: created.article_id,
        };
        let got = edit_article_detail(TEST_IP, &user, &params, &path, &Context::default()).await;

        let line = |utf8, dbcs: &[u8]| {
            let rune = Rune {
                dbcs: dbcs.into(),
                ..rune(utf8)
            };
            Slice::from(vec![Some(rune)])
        };
        let want = EditArticleResult {
            content: vec![
                line("測試2", b"\xb4\xfa\xb8\xd52\r"),
                line("測試3", b"\xb4\xfa\xb8\xd53\r"),
            ]
            .into(),
            mtime: Time8(1583511858),
            title: "this is a test".into(),
            class: "測試".into(),

            token_user: "SYSOP".into(),
            ..Default::default()
        };
        assert_eq!(got, Ok(want));
    });
}
