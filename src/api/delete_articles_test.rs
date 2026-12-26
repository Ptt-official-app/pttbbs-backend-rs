use super::create_article_test::{create_test_article, lines_of, store_sysop_and_board};
use super::testinit::{TEST_IP, setup_test};
use super::*;
use crate::go_test;
use crate::testutil::block_on;

#[test]
fn test_delete_articles() {
    let t = go_test!("TestDeleteArticles");
    let _state = setup_test();
    let created = block_on(async {
        store_sysop_and_board("testBoardSummaryWhoAmI_b").await;
        create_test_article("WhoAmI", lines_of(&["測試0"])).await
    });

    t.run_async("test delete article success", async {
        let user = UserInfo::new("SYSOP".into(), true);
        let params = DeleteArticlesParams {
            article_ids: vec![created.article_id].into(),
        };
        let path = DeleteArticlesPath {
            fboard_id: "WhoAmI".into(),
        };
        let got = delete_articles(TEST_IP, &user, &params, &path, &Context::default()).await;
        let want = DeleteArticlesResult {
            success: true,
            token_user: "SYSOP".into(),
        };
        assert_eq!(got, Ok(want));
    });
}
