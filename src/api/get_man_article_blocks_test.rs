use super::articles_testinit::*;
use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::testutil::block_on;
use crate::types::Time8;

#[test]
fn test_get_man_article_blocks() {
    let t = go_test!("TestGetManArticleBlocks");
    let _state = setup_test();
    block_on(async {
        store_users_and_boards().await;
        store_man_articles().await;
    });
    let path = GetManArticleBlocksPath {
        fboard_id: "WhoAmI".into(),
        farticle_id: "M.1608386280.A.BC9".into(),
    };
    let want = GetManArticleBlocksResult {
        content: man_content(),
        create_time: Time8(1608386280),
        mtime: Time8(1608386280),
        title: "[心得] 測試一下特殊字～".into(),
        token_user: "SYSOP".into(),
        ..Default::default()
    };
    t.run_async("", async {
        let (user, c) = (login_user("SYSOP"), Context::default());
        let params = GetManArticleBlocksParams::new();
        let got = get_man_article_blocks(REMOTE_ADDR, &user, &params, &path, &c).await;
        assert_eq!(got, Ok(want));
    });
}
