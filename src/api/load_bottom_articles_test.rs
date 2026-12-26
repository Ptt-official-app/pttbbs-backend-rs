use super::articles_testinit::*;
use super::testinit::setup_test;
use super::*;
use crate::apitypes::ArticleSummary;
use crate::go_test;
use crate::testutil::block_on;
use crate::types::Time8;

#[test]
fn test_load_bottom_articles() {
    let t = go_test!("TestLoadBottomArticles");
    let _state = setup_test();
    block_on(async {
        store_users_and_boards().await;
        mark_read("SYSOP", WHO_AM_I, "19bWBI4Z", Time8(1534567891)).await;
        mark_read("SYSOP", WHO_AM_I, "1VrooM21", Time8(1234567800)).await;
        store_posts("WhoAmI", WHO_AM_I, true).await;
    });
    // The user is only in the whole result.
    let of_nobody = |article| ArticleSummary {
        token_user: "".into(),
        deletable: true,
        ..article
    };
    let list = [
        ArticleSummary {
            editable: true,
            ..of_nobody(this_is_sysop())
        },
        ArticleSummary {
            read: true,
            ..of_nobody(and_then())
        },
        of_nobody(new_book()),
    ];
    let want = LoadBottomArticlesResult {
        list: list.map(Some).into_iter().collect(),
        token_user: "SYSOP".into(),
    };
    t.run_async("", async {
        let (user, c) = (login_user("SYSOP"), Context::default());
        let path = LoadBottomArticlesPath {
            fboard_id: "WhoAmI".into(),
        };
        let got = load_bottom_articles(REMOTE_ADDR, &user, &NoParams {}, &path, &c).await;
        assert_eq!(got, Ok(want));
    });
}
