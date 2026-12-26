use super::testinit::*;
use super::*;
use crate::api::deserialize_articles_and_update_db;
use crate::go_test;
use crate::pttbbs::bbs::ArticleSummary;
use crate::pttbbs::types::Time4;
use crate::schema::ArticleSummaryWithRegex;
use crate::testutil::block_on;
use crate::types::{NanoTS, now_nano_ts};

fn strings<const N: usize>(texts: [&str; N]) -> crate::gocompat::Slice<String> {
    texts.map(String::from).into_iter().collect()
}

#[test]
fn test_load_general_articles_core_ptt() {
    let t = go_test!("Test_loadGeneralArticlesCorePtt");
    let _state = setup_test();

    let update_nano_ts = now_nano_ts();
    let want = [
        ArticleSummaryWithRegex {
            bboard_id: who_am_i(),
            article_id: "1VrooM21".into(),
            board_article_id: "10_WhoAmI:1VrooM21".into(),

            is_deleted: false,
            create_time: NanoTS(1607937174000000000),
            mtime: NanoTS(1607937100000000000),
            recommend: 3,
            owner: "teemo".into(),
            title: "再來呢？～".into(),
            class: "問題".into(),
            money: 12,
            idx: "1607937174@1VrooM21".into(),
            full_title: "[問題]再來呢？～".into(),
            title_regex: strings([
                "再",
                "來",
                "呢",
                "？",
                "～",
                "再來",
                "來呢",
                "呢？",
                "？～",
                "再來呢",
                "來呢？",
                "呢？～",
                "再來呢？",
                "來呢？～",
                "再來呢？～",
            ]),
            update_nano_ts,
            ..Default::default()
        },
        ArticleSummaryWithRegex {
            bboard_id: who_am_i(),
            article_id: "19bWBI4Z".into(),
            board_article_id: "10_WhoAmI:19bWBI4Z".into(),

            is_deleted: false,
            create_time: NanoTS(1234567890000000000),
            mtime: NanoTS(1234567889000000000),
            recommend: 8,
            owner: "okcool".into(),
            title: "然後呢？～".into(),
            class: "問題".into(),
            money: 3,
            idx: "1234567890@19bWBI4Z".into(),
            full_title: "[問題]然後呢？～".into(),
            title_regex: strings([
                "然",
                "後",
                "呢",
                "？",
                "～",
                "然後",
                "後呢",
                "呢？",
                "？～",
                "然後呢",
                "後呢？",
                "呢？～",
                "然後呢？",
                "後呢？～",
                "然後呢？～",
            ]),
            update_nano_ts,
            ..Default::default()
        },
    ];
    t.run_async("", async {
        let got = load_general_articles_core_ptt(&who_am_i(), "", update_nano_ts).await;
        let (got, next_idx) = got.unwrap();
        assert_eq!(got[..], want);
        assert_eq!(next_idx, "1234560000@19bUG021");
    });
}

#[test]
fn test_load_bottom_articles_ptt() {
    let t = go_test!("Test_loadBottomArticlesPtt");
    let _state = setup_test();
    t.run_async("", async {
        load_bottom_articles_ptt(&who_am_i(), now_nano_ts())
            .await
            .unwrap();
    });
}

#[test]
fn test_load_general_articles_stores_articles_of_every_page() {
    let _t = go_test!("TestLoadGeneralArticles_storesArticlesOfEveryPage");
    let _state = setup_test();
    block_on(async {
        seed_who_am_i_board().await;

        load_general_articles().await.unwrap();

        // 1VrooM21 and 19bWBI4Z are on the first page, 19bUG021 is on the last page.
        for article_id in ["1VrooM21", "19bWBI4Z", "19bUG021"] {
            assert!(!stored_article(article_id).await.is_deleted, "{article_id}");
        }
    });
}

#[test]
fn test_load_general_articles_marks_articles_no_longer_on_board_deleted() {
    let _t = go_test!("TestLoadGeneralArticles_marksArticlesNoLongerOnBoardDeleted");
    let _state = setup_test();
    block_on(async {
        seed_who_am_i_board().await;
        let gone = ArticleSummary {
            bboard_id: who_am_i(),
            article_id: "1Gone001".into(),
            filename: "M.1100000000.A.001".into(),
            create_time: Time4(1100000000),
            mtime: Time4(1100000000),
            owner: "SYSOP".into(),
            idx: "1100000000@1Gone001".into(),
            ..Default::default()
        };
        deserialize_articles_and_update_db(&[Some(gone)], now_nano_ts(), false)
            .await
            .unwrap();

        load_general_articles().await.unwrap();

        assert!(stored_article("1Gone001").await.is_deleted);
    });
}
