use super::testinit::setup_test;
use super::*;
use crate::bson_m;
use crate::go_test;
use crate::gocompat::Slice;
use crate::pttbbs::bbs::ArticleID;
use crate::testutil::block_on;
use crate::types::NanoTS;

fn read_article(board_id: &str, article_id: &str, nano_ts: i64) -> UserReadArticle {
    UserReadArticle {
        user_id: "testuser0".into(),
        board_id: board_id.into(),
        article_id: article_id.into(),
        board_article_id: Default::default(),
        read_update_nano_ts: NanoTS(nano_ts),
    }
}

#[test]
fn test_update_user_read_articles() {
    let t = go_test!("TestUpdateUserReadArticles");
    let _state = setup_test();

    let nano_ts = 1234567890000000000;
    let article_ids = ["testarticle0", "testarticle1", "testarticle2"];
    let mut articles = article_ids.map(|id| read_article("10_WhoAmI", id, nano_ts));
    let expected = article_ids.map(|id| UserReadArticle {
        board_article_id: format!("10_WhoAmI:{id}").as_str().into(),
        ..read_article("10_WhoAmI", id, nano_ts)
    });
    let article_ids: Slice<ArticleID> = article_ids.map(ArticleID::from).into_iter().collect();
    for _ in 0..2 {
        t.run_async("", async {
            let result = update_user_read_articles(&mut articles, NanoTS(nano_ts)).await;
            assert_eq!(result, Ok(()));
            assert_eq!(articles, expected);

            let board_id = "10_WhoAmI".into();
            let found = find_user_read_articles(&"testuser0".into(), &board_id, &article_ids).await;
            let mut got = found.unwrap();
            got.sort_by(|a, b| a.article_id.cmp(&b.article_id));
            assert_eq!(*got, expected);
        });
    }
}

#[test]
fn test_update_user_read_article() {
    let t = go_test!("TestUpdateUserReadArticle");
    let _state = setup_test();

    let mut article = read_article("10_WhoAmI", "testarticle0", 1234567890000000000);
    let expected = UserReadArticle {
        board_article_id: "10_WhoAmI:testarticle0".into(),
        ..article.clone()
    };
    for _ in 0..2 {
        t.run_async("", async {
            assert_eq!(update_user_read_article(&mut article).await, Ok(()));
            assert_eq!(article, expected);

            let query = bson_m! {
                USER_ARTICLE_USER_ID_B => article.user_id,
                USER_ARTICLE_BOARD_ID_B => article.board_id,
                USER_ARTICLE_ARTICLE_ID_B => article.article_id,
            };
            let got: UserReadArticle = USER_ARTICLE_C.get().find_one(&query, None).await.unwrap();
            assert_eq!(got, expected);
        });
    }
}

#[test]
fn test_update_user_read_articles_same_article_id_in_other_board() {
    let _t = go_test!("TestUpdateUserReadArticles_sameArticleIDInOtherBoard");
    let _state = setup_test();

    block_on(async {
        let mut rows = ["10_WhoAmI", "11_Other"].map(|id| read_article(id, "samearticle", 1000));
        update_user_read_articles(&mut rows, NanoTS(1000))
            .await
            .unwrap();
        // Only the row of 11_Other is newer.
        let mut row = [read_article("11_Other", "samearticle", 2000)];
        update_user_read_articles(&mut row, NanoTS(2000))
            .await
            .unwrap();

        let article_ids = Slice::from(vec![ArticleID::from("samearticle")]);
        for (board_id, expected) in [("10_WhoAmI", 1000), ("11_Other", 2000)] {
            let user_id = "testuser0".into();
            let got = find_user_read_articles(&user_id, &board_id.into(), &article_ids).await;
            let got = got.unwrap();
            let times = got.iter().map(|each| each.read_update_nano_ts);
            assert_eq!(times.collect::<Vec<_>>(), [NanoTS(expected)]);
        }
    });
}
