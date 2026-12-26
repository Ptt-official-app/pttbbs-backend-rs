use super::articles_testinit::*;
use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::schema::{ArticleSummaryWithRegex, update_article_summary_with_regexes};
use crate::testutil::block_on;
use crate::types::NanoTS;

async fn search(keyword: String) -> ApiResult<LoadGeneralArticlesResult> {
    let (user, c) = (minor("SYSOP"), Context::default());
    let path = LoadGeneralArticlesPath {
        fboard_id: "WhoAmI".into(),
    };
    let params = LoadGeneralArticlesParams {
        keyword,
        max: 200,
        descending: true,
        ..Default::default()
    };
    load_general_articles_by_keyword(REMOTE_ADDR, &user, &params, &path, &c).await
}

#[test]
fn test_load_general_articles_by_keyword_too_many_keywords() {
    let _t = go_test!("TestLoadGeneralArticlesByKeywordTooManyKeywords");
    let _state = setup_test();
    let got = block_on(search(["然後"; 11].join(" ")));
    assert_eq!(got, Err(Failure::new(400, ERR_TOO_MANY_KEYWORDS)));
}

#[test]
fn ten_keywords_are_not_too_many() {
    let _state = setup_test();
    block_on(async {
        store_users_and_boards().await;
        store_posts("WhoAmI", WHO_AM_I, false).await;
        let found = search(["然後"; 10].join(" ")).await.unwrap();
        assert_eq!(found.list.len(), 1);
    });
}

#[test]
fn a_page_without_a_match_tells_where_to_go_on() {
    let _state = setup_test();
    block_on(async {
        store_users_and_boards().await;
        let article = |idx: usize, title: &str| {
            let article_id = format!("1VrooM{idx:02}");
            ArticleSummaryWithRegex {
                bboard_id: WHO_AM_I.into(),
                article_id: article_id.as_str().into(),
                create_time: NanoTS(1607937174000000000),
                title: title.into(),
                title_regex: vec!["標題很長的".to_string()].into(),
                idx: format!("1607937174@{article_id}"),
                ..Default::default()
            }
        };
        let others = (1..30).map(|idx| article(idx, "標題很長的測驗"));
        let articles: Vec<_> = others.chain([article(0, "標題很長的測試")]).collect();
        update_article_summary_with_regexes(&articles, NanoTS(1))
            .await
            .unwrap();

        let page = async |start_idx: &str| {
            let (user, c) = (minor("SYSOP"), Context::default());
            let path = LoadGeneralArticlesPath {
                fboard_id: "WhoAmI".into(),
            };
            let params = LoadGeneralArticlesParams {
                keyword: "標題很長的測試".into(),
                start_idx: start_idx.into(),
                max: 1,
                descending: true,
            };
            let page = load_general_articles(REMOTE_ADDR, &user, &params, &path, &c);
            let page = page.await.unwrap();
            let titles = page.list.iter().flatten().map(|each| each.title.clone());
            (titles.collect::<Vec<_>>(), page.next_idx)
        };
        // Ten rounds of two articles have been read.
        let next_idx = "1607937174@1VrooM09";
        assert_eq!(page("").await, (vec![], next_idx.to_string()));
        let found = vec!["標題很長的測試".to_string()];
        assert_eq!(page(next_idx).await, (found, String::new()));
    });
}
