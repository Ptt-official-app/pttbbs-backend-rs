use mongodb::bson::doc;

use super::article_test::{bottom_article, bottom_article_summary};
use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::gocompat::Slice;
use crate::gocompat::bson::to_document;
use crate::mockhttp::load_general_articles;
use crate::pttbbs::bbs::to_article_id;
use crate::pttbbs::bbs::{self, deserialize_article_idx_str, serialize_article_idx_str};
use crate::pttbbs::ptttype::Filename_t;
use crate::pttbbs::types::Time4;
use crate::testutil::{block_on, fixture};
use crate::types::{NanoTS, now_nano_ts, time4_to_nano_ts, to_board_article_id};
use crate::{bson_m, db::M};

/// The articles that the mocked backend answers with.
pub(super) fn general_articles() -> Vec<bbs::ArticleSummary> {
    let articles = load_general_articles(None).articles;
    articles.into_iter().map(Option::unwrap).collect()
}

fn general_summaries(update_nano_ts: NanoTS) -> Vec<ArticleSummary> {
    let articles = general_articles();
    let articles = articles.iter();
    articles
        .map(|each| ArticleSummary::new(each, update_nano_ts))
        .collect()
}

/// What Go makes of [`general_articles`].
fn expected_summaries(update_nano_ts: NanoTS) -> Vec<ArticleSummary> {
    let summaries: Slice<ArticleSummary> = fixture::schema_var("generalSummaries");
    let summaries = summaries.into_iter();
    summaries
        .map(|each| ArticleSummary {
            update_nano_ts,
            ..each
        })
        .collect()
}

#[test]
fn test_update_article_summaries() {
    let t = go_test!("TestUpdateArticleSummaries");
    let _state = setup_test();

    let update_nano_ts0 = now_nano_ts() - NanoTS(200);
    let summaries0 = general_summaries(update_nano_ts0);
    let summary0 = ArticleSummary {
        bboard_id: "10_WhoAmI".into(),
        article_id: "19bWBI4Z".into(),
        board_article_id: "10_WhoAmI:19bWBI4Z".into(),
        create_time: NanoTS(1234567890000000000),
        mtime: NanoTS(1234567889000000000),
        recommend: 8,
        owner: "okcool".into(),
        full_title: "[問題]然後呢？～".into(),
        title: "然後呢？～".into(),
        money: 3,
        class: "問題".into(),
        update_nano_ts: update_nano_ts0,
        idx: "1234567890@19bWBI4Z".into(),
        ..Default::default()
    };
    let summary1 = ArticleSummary {
        bboard_id: "10_WhoAmI".into(),
        article_id: "1VrooM21".into(),
        board_article_id: "10_WhoAmI:1VrooM21".into(),
        create_time: NanoTS(1607937174000000000),
        mtime: NanoTS(1607937100000000000),
        recommend: 3,
        owner: "teemo".into(),
        full_title: "[問題]再來呢？～".into(),
        title: "再來呢？～".into(),
        money: 12,
        class: "問題".into(),
        update_nano_ts: update_nano_ts0,
        idx: "1607937174@1VrooM21".into(),
        ..Default::default()
    };
    let update_nano_ts1 = now_nano_ts() - NanoTS(100);
    let summary2 = ArticleSummary {
        recommend: 4,
        owner: "teem2".into(),
        full_title: "[問題]再來呢2？～".into(),
        title: "再來呢2？～".into(),
        money: 15,
        update_nano_ts: update_nano_ts1,
        ..summary1.clone()
    };
    let update_nano_ts2 = now_nano_ts();
    let summary3 = ArticleSummary {
        recommend: 12,
        full_title: "[問題]再來呢3？～".into(),
        title: "再來呢3？～".into(),
        money: 20,
        update_nano_ts: update_nano_ts2,
        ..summary1.clone()
    };

    let cases = [
        (summaries0.clone(), update_nano_ts1, summary0),
        (summaries0, update_nano_ts1, summary1),
        (vec![summary2.clone()], update_nano_ts1, summary2),
        (vec![summary3.clone()], update_nano_ts2, summary3),
    ];
    for (summaries, update_nano_ts, expected) in cases {
        t.run_async("", async {
            let result = update_article_summaries(&summaries, update_nano_ts).await;
            assert_eq!(result, Ok(()));
            let got = get_article_summary(&expected.bboard_id, &expected.article_id).await;
            assert_eq!(got, Ok(Some(expected)));
        });
    }
}

#[test]
fn test_get_article_summaries_by_owner_id() {
    let t = go_test!("TestGetArticleSummariesByOwnerID");
    let _state = setup_test();

    let update_nano_ts = now_nano_ts() - NanoTS(200);
    let summaries = general_summaries(update_nano_ts);
    block_on(update_article_summaries(&summaries, update_nano_ts)).unwrap();

    let summaries = expected_summaries(update_nano_ts);
    for (owner_id, expected) in [("teemo", &summaries[0]), ("okcool", &summaries[1])] {
        t.run_async("", async {
            let owner = owner_id.into();
            let got = get_article_summaries_by_owner_id(&owner, NanoTS(0), false, 200).await;
            assert_eq!(got, Ok(vec![expected.clone()].into()));
        });
    }
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| item.to_string()).collect()
}

fn patterns() -> [M; 2] {
    ["defgh", "ijklm"].map(|pattern| {
        bson_m! {
            ARTICLE_BBOARD_ID_B => "test".to_string(),
            ARTICLE_TITLE_REGEX_B => pattern.to_string(),
        }
    })
}

#[test]
fn test_get_article_summaries_by_regex_pattern_list() {
    let t = go_test!("Test_getArticleSummariesByRegexPatternList");
    t.run("", || {
        let keywords = strings(&["abc", "defgh", "ijklmnop"]);
        let (first_pattern, got) = pattern_list(&"test".into(), &keywords);
        assert_eq!(first_pattern, "abc");
        let got = got.iter().map(|each| to_document(each).unwrap());
        let expected = ["defgh", "ijklm"].map(|title| doc! { "bid": "test", "title_regex": title });
        assert_eq!(got.collect::<Vec<_>>(), expected);
    });
}

#[test]
fn test_get_article_summaries_by_regex_set_query() {
    let t = go_test!("Test_getArticleSummariesByRegexSetQuery");

    let second = doc! { "bid": "test", "title_regex": "defgh" };
    let third = doc! { "bid": "test", "title_regex": "ijklm" };
    let expected0 = doc! { "$and": [
        { "bid": "test", "title_regex": "abc", "deleted": { "$exists": false } },
        second.clone(),
        third.clone(),
    ] };
    let expected1 = doc! { "$or": [
        { "$and": [
            {
                "bid": "test",
                "title_regex": "abc",
                "deleted": { "$exists": false },
                "create_time_nano_ts": { "$lt": 1234567890000000000_i64 },
            },
            second.clone(),
            third.clone(),
        ] },
        { "$and": [
            {
                "bid": "test",
                "title_regex": "abc",
                "deleted": { "$exists": false },
                "create_time_nano_ts": 1234567890000000000_i64,
                "aid": { "$lte": "aid0" },
            },
            second,
            third,
        ] },
    ] };
    let cases = [
        (NanoTS(0), "", false, expected0),
        (NanoTS(1234567890000000000), "aid0", true, expected1),
    ];
    for (create_nano_ts, article_id, descending, expected) in cases {
        t.run("", || {
            let article = article_id.into();
            let board = "test".into();
            let patterns = patterns();
            let got = search_query(
                &board,
                "abc",
                &patterns,
                create_nano_ts,
                &article,
                descending,
            );
            assert_eq!(to_document(&got).unwrap(), expected);
        });
    }
}

#[test]
fn test_get_article_summaries_by_regex() {
    let t = go_test!("TestGetArticleSummariesByRegex");
    let _state = setup_test();

    let update_nano_ts = now_nano_ts() - NanoTS(200);
    let summaries = expected_summaries(update_nano_ts);
    let title = "有沒有這一些事情的八卦呢？～";
    let with_regex = ArticleSummaryWithRegex {
        bboard_id: "10_WhoAmI".into(),
        article_id: "testAid0".into(),
        board_article_id: "10_WhoAmI:testAid0".into(),
        create_time: NanoTS(1234567890000000000),
        mtime: NanoTS(1234567890000000000),
        title: title.into(),
        class: "問題".into(),
        title_regex: article_title_to_title_regex(title),
        update_nano_ts: NanoTS(1234567890000000000),
        ..Default::default()
    };
    let summary = ArticleSummary {
        bboard_id: "10_WhoAmI".into(),
        article_id: "testAid0".into(),
        board_article_id: "10_WhoAmI:testAid0".into(),
        create_time: NanoTS(1234567890000000000),
        mtime: NanoTS(1234567890000000000),
        title: title.into(),
        class: "問題".into(),
        update_nano_ts: NanoTS(1234567890000000000),
        ..Default::default()
    };
    block_on(async {
        let general_articles = general_articles();
        let general_articles = general_articles.iter();
        let with_regexes: Vec<ArticleSummaryWithRegex> = general_articles
            .map(|each| ArticleSummaryWithRegex::new(each, update_nano_ts, false))
            .collect();
        update_article_summary_with_regexes(&with_regexes, update_nano_ts)
            .await
            .unwrap();
        update_article_summary_with_regexes(&[with_regex], update_nano_ts)
            .await
            .unwrap();
    });

    let cases = [
        (strings(&["再來"]), vec![summaries[0].clone()]),
        (strings(&["然後"]), vec![summaries[1].clone()]),
        (strings(&["然後", "再來"]), vec![]),
        (strings(&["有沒有這一些", "八卦"]), vec![summary]),
    ];
    for (keywords, expected) in cases {
        t.run_async("", async {
            let (board, article) = ("10_WhoAmI".into(), "".into());
            let (got, next_idx) =
                get_article_summaries_by_regex(&board, &keywords, NanoTS(0), &article, true, 200)
                    .await
                    .unwrap();
            assert_eq!(got, expected.into());
            assert_eq!(next_idx, "");
        });
    }
}

#[test]
fn test_get_bottom_article_summaries() {
    let t = go_test!("TestGetBottomArticleSummaries");
    let _state = setup_test();
    let update_nano_ts = NanoTS(1734567890000000000);
    let articles = [bottom_article()];
    block_on(update_article_summary_with_regexes(
        &articles,
        update_nano_ts,
    ))
    .unwrap();

    t.run_async("", async {
        let got = get_bottom_article_summaries(&"board0".into()).await;
        assert_eq!(got, Ok(vec![bottom_article_summary()].into()));
    });
}

#[test]
fn test_get_bottom_article_summaries_deleted() {
    let _t = go_test!("TestGetBottomArticleSummaries_deleted");
    let _state = setup_test();

    let article = ArticleSummaryWithRegex {
        bboard_id: "board0".into(),
        article_id: "1VtW-QXT".into(),
        board_article_id: "board0:1VtW-QXT".into(),
        create_time: NanoTS(1608388506000000000),
        owner: "SYSOP".into(),
        idx: "1608388506@1VtW-QXT".into(),
        update_nano_ts: NanoTS(1734567890000000000),
        is_bottom: true,
        ..Default::default()
    };
    block_on(async {
        let board = "board0".into();
        update_article_summary_with_regexes(&[article], NanoTS(1734567890000000000))
            .await
            .unwrap();
        let got = get_bottom_article_summaries(&board).await.unwrap();
        assert_eq!(got.len(), 1);

        let ids = vec!["1VtW-QXT".into()].into();
        delete_articles(&board, &ids, NanoTS(1734567891000000000))
            .await
            .unwrap();
        let got = get_bottom_article_summaries(&board).await;
        assert_eq!(got, Ok(Slice::nil()));
    });
}

#[test]
fn test_get_article_summaries() {
    let t = go_test!("TestGetArticleSummaries");
    let _state = setup_test();
    let update_nano_ts = NanoTS(1734567890000000000);
    let articles = [bottom_article()];
    block_on(update_article_summary_with_regexes(
        &articles,
        update_nano_ts,
    ))
    .unwrap();

    t.run_async("", async {
        let got = get_article_summaries(&"board0".into(), "", false, 0).await;
        assert_eq!(got, Ok(vec![bottom_article_summary()].into()));
    });
}

#[test]
fn test_get_article_summaries_by_regex_scan_cap() {
    let _t = go_test!("TestGetArticleSummariesByRegex_scanCap");
    let _state = setup_test();

    // The 6-rune keyword matches the 5-gram regex of every title below, but only the
    // oldest article contains the whole keyword. The newer ones are rejected after the read.
    let keywords = strings(&["aaaaaa"]);
    let n_invalid = MAX_ARTICLE_SUMMARIES_BY_REGEX_ROUNDS as i32 * 2 + 5;

    let board: bbs::BBoardID = "10_WhoAmI".into();
    let new_article = |idx: i32, title: &str| {
        let filename = format!("M.{}.A.000", 1600000000 + idx);
        let article_id = to_article_id(&Filename_t::new(filename.as_bytes()));
        let create_time = Time4(1600000000 + idx);
        ArticleSummaryWithRegex {
            bboard_id: board.clone(),
            article_id: article_id.clone(),
            board_article_id: to_board_article_id(&board, &article_id),
            create_time: time4_to_nano_ts(create_time),
            mtime: time4_to_nano_ts(create_time),
            title: title.into(),
            title_regex: article_title_to_title_regex(title),
            idx: serialize_article_idx_str(&bbs::ArticleSummary {
                article_id,
                create_time,
                ..Default::default()
            }),
            update_nano_ts: NanoTS(1234567890000000000),
            ..Default::default()
        }
    };
    let mut articles = vec![new_article(0, "aaaaaa valid")];
    articles.extend((1..=n_invalid).map(|i| new_article(i, "aaaaab invalid aaaaa")));

    block_on(async {
        update_article_summary_with_regexes(&articles, NanoTS(1234567890000000000))
            .await
            .unwrap();
        // limit 2: each round reads 3 articles.
        let search = |create_nano_ts, article_id| {
            let (board, keywords) = (&board, &keywords);
            async move {
                get_article_summaries_by_regex(
                    board,
                    keywords,
                    create_nano_ts,
                    &article_id,
                    true,
                    2,
                )
                .await
                .unwrap()
            }
        };
        let (result, mut next_idx) = search(NanoTS(0), "".into()).await;
        assert!(result.is_empty());
        assert_ne!(next_idx, "");

        // continuing from next_idx finally reaches the valid article.
        let mut found = Slice::nil();
        for _ in 0..10 {
            let (create_time, article_id) = deserialize_article_idx_str(&next_idx).unwrap();
            (found, next_idx) = search(time4_to_nano_ts(create_time), article_id).await;
            if !found.is_empty() {
                break;
            }
        }
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].article_id, "1VNX0000");
        assert_eq!(next_idx, "");
    });
}
