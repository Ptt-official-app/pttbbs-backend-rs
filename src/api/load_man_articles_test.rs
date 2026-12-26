use super::articles_testinit::*;
use super::testinit::setup_test;
use super::*;
use crate::apitypes::ManArticleSummary;
use crate::go_test;
use crate::testutil::block_on;
use crate::types::Time8;

#[test]
fn test_load_man_articles() {
    let t = go_test!("TestLoadManArticles");
    let _state = setup_test();
    block_on(async {
        store_users_and_boards().await;
        store_man_articles().await;
    });
    let articles = [
        (
            "M.1584665022.A.ED0",
            1584665022,
            "[問卦] 為何打麻將叫賭博但買股票叫投資？",
        ),
        ("M.1608386280.A.BC9", 1608386280, "[心得] 測試一下特殊字～"),
        (
            "M.1608388506.A.85D",
            1608388506,
            "[閒聊] 所以特殊字真的是有綠色的∼",
        ),
        (
            "M.1607202240.A.30D",
            1607202240,
            "[新聞] TVBS六都民調 侯奪冠、盧升第四、柯墊底",
        ),
        ("M.1607937174.A.081", 1607937174, "[閒聊] 新書的情報"),
        ("M.1234567890.A.123", 1234567890, "[問題]然後呢？～"),
        ("M.1234560000.A.081", 1234560000, "[問題]這是 SYSOP"),
        ("M.1607937176.A.081", 1607937176, "[心得] 測試一下特殊字～"),
        ("M.1234567892.A.123", 1234567892, "[問題]然後呢？～"),
    ];
    let articles = articles.map(|(article_id, time, title)| {
        Some(ManArticleSummary {
            fboard_id: "WhoAmI".into(),
            article_id: article_id.into(),
            create_time: Time8(time),
            mtime: Time8(time),
            title: title.into(),
            ..Default::default()
        })
    });
    let want = LoadManArticlesResult {
        list: articles.into_iter().collect(),
        token_user: "SYSOP".into(),
    };
    t.run_async("", async {
        let (user, c) = (login_user("SYSOP"), Context::default());
        let params = LoadManArticlesParams::default();
        let path = LoadManArticlesPath {
            fboard_id: "WhoAmI".into(),
        };
        let got = load_man_articles("testIP", &user, &params, &path, &c).await;
        assert_eq!(got, Ok(want));
    });
}
