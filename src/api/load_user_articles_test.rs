use std::time::Duration;

use tokio::time::timeout;

use super::articles_testinit::*;
use super::testinit::setup_test;
use super::*;
use crate::apitypes::ArticleSummary;
use crate::go_test;
use crate::schema;
use crate::testutil::block_on;
use crate::types::{NanoTS, Time8, to_board_article_id};

const TIME_LIMIT: Duration = Duration::from_secs(5);

async fn load(
    user: &UserInfo,
    params: &LoadUserArticlesParams,
    owner_id: &str,
) -> ApiResult<LoadUserArticlesResult> {
    let path = LoadUserArticlesPath {
        user_id: owner_id.into(),
    };
    load_user_articles(REMOTE_ADDR, user, params, &path, &Context::default()).await
}

#[test]
fn test_load_user_articles() {
    let t = go_test!("TestLoadUserArticles");
    let _state = setup_test();
    block_on(async {
        store_users_and_boards().await;
        mark_read("SYSOP", WHO_AM_I, "19bWBI4Z", Time8(1534567891)).await;
        mark_read("SYSOP", WHO_AM_I, "1VrooM21", Time8(1234567800)).await;
        store_posts("WhoAmI", WHO_AM_I, false).await;
        store_posts("SYSOP", "1_SYSOP", false).await;
    });
    let on_sysop = ArticleSummary {
        fboard_id: "SYSOP".into(),
        url: "http://localhost:5173/board/SYSOP/article/M.1234567892.A.123".into(),
        ..summary(
            "M.1234567892.A.123",
            "1234567892@19bWBK4Z",
            1234567889,
            24,
            "teemo",
            "然後呢？～",
            "問題",
        )
    };
    let read = ArticleSummary {
        read: true,
        ..and_then()
    };
    let of_teemo = vec![new_book(), on_sysop.clone()];
    let params = |start_idx: &str, max| LoadUserArticlesParams {
        start_idx: start_idx.into(),
        descending: true,
        max,
    };
    for (name, params, owner_id, list) in [
        ("", LoadUserArticlesParams::new(), "teemo", of_teemo.clone()),
        ("", LoadUserArticlesParams::new(), "okcool", vec![read]),
        ("", LoadUserArticlesParams::new(), "nonexists", vec![]),
        ("limit to 2", params("", 2), "teemo", of_teemo),
        (
            "with start-idx",
            params("1234567892@19bWBK4Z", 1),
            "teemo",
            vec![on_sysop],
        ),
    ] {
        t.run_async(name, async {
            let want = LoadUserArticlesResult {
                list: list.into_iter().map(Some).collect(),
                next_idx: String::new(),
                token_user: "SYSOP".into(),
            };
            let got = load(&login_user("SYSOP"), &params, owner_id).await;
            assert_eq!(got, Ok(want));
        });
    }
}

#[test]
fn test_load_user_articles_restricted_board() {
    let _t = go_test!("TestLoadUserArticles_restrictedBoard");
    let _state = setup_test();
    block_on(async {
        store_over18_and_normal_boards().await;
        store_articles_of_teemo().await;
        let params = LoadUserArticlesParams::new();

        // no over-18 cookie: the over-18 board must be filtered out.
        let got = load(&minor("chhsiao123"), &params, "teemo").await.unwrap();
        let boards = got
            .list
            .iter()
            .flatten()
            .map(|each| each.fboard_id.to_string());
        assert_eq!(boards.collect::<Vec<_>>(), ["SYSOP"]);

        // SYSOP can read both.
        let got = load(&login_user("SYSOP"), &params, "teemo").await.unwrap();
        assert_eq!(got.list.len(), 2);
    });
}

const SAME_TIME: i64 = 1607937176;

/// Articles at [`SAME_TIME`] on the board for adults, except for the one with `readable_idx`, and
/// then `later` readable ones, a second apart from each other.
async fn store_articles_of_one_time(
    number: i64,
    readable_idx: Option<i64>,
    later: i64,
    is_descending: bool,
) {
    store_over18_and_normal_boards().await;
    let article = |idx: i64, board_id: &str, create_time: i64| {
        let article_id = format!("1VrooM{idx:02}");
        schema::ArticleSummary {
            bboard_id: board_id.into(),
            article_id: article_id.as_str().into(),
            board_article_id: to_board_article_id(&board_id.into(), &article_id.as_str().into()),
            owner: "teemo".into(),
            create_time: NanoTS(create_time * 1_000_000_000),
            idx: format!("{create_time}@{article_id}"),
            ..Default::default()
        }
    };
    let direction = if is_descending { -1 } else { 1 };
    let same_time = (0..number).map(|idx| {
        let is_readable = readable_idx == Some(idx);
        let board_id = if is_readable { "1_SYSOP" } else { WHO_AM_I };
        article(idx, board_id, SAME_TIME)
    });
    let later = (1..=later).map(|idx| {
        let create_time = SAME_TIME + direction * idx;
        article(number + idx - 1, "1_SYSOP", create_time)
    });
    let articles: Vec<_> = same_time.chain(later).collect();
    schema::update_article_summaries(&articles, NanoTS(1234567890000000000))
        .await
        .unwrap();
}

/// The times of the articles, and the next index.
async fn load_as_minor(limit: isize, is_descending: bool) -> (Vec<i64>, String) {
    let params = LoadUserArticlesParams {
        start_idx: String::new(),
        descending: is_descending,
        max: limit,
    };
    let user = minor("chhsiao123");
    let got = timeout(TIME_LIMIT, load(&user, &params, "teemo")).await;
    let got = got.expect("the articles take too long").unwrap();
    let times = got.list.iter().flatten().map(|each| each.create_time.0);
    (times.collect(), got.next_idx)
}

#[test]
fn articles_after_many_unreadable_ones_of_the_same_time_are_found() {
    for is_descending in [true, false] {
        let (first, second) = match is_descending {
            true => (1607937175, "1607937174@1VrooM06"),
            false => (1607937177, "1607937178@1VrooM06"),
        };
        for (later, times, next_idx) in [
            (0, vec![], ""),
            (1, vec![first], ""),
            (2, vec![first], second),
        ] {
            let _state = setup_test();
            block_on(async {
                store_articles_of_one_time(5, None, later, is_descending).await;
                let got = load_as_minor(1, is_descending).await;
                assert_eq!(
                    got,
                    (times, next_idx.to_string()),
                    "{is_descending} {later}"
                );
            });
        }
    }
}

#[test]
fn an_article_among_many_of_the_same_time_is_listed_once() {
    let _state = setup_test();
    block_on(async {
        store_articles_of_one_time(20, Some(4), 1, false).await;
        let got = load_as_minor(2, false).await;
        assert_eq!(got, (vec![1607937176, 1607937177], String::new()));
    });
}
