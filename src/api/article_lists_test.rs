//! What every handler that lists something has in common.

use axum::http::Method;
use axum::routing::{MethodRouter, get};

use super::all_guest_routes_test::seed_ptt_web_board;
use super::articles_testinit::*;
use super::testinit::{TestRequest, enable_all_guest_mode, setup_test};
use super::*;
use crate::testutil::block_on;

const ARTICLE: &str = "M.1607937174.A.081";

fn route_of(name: &str) -> (&'static str, MethodRouter) {
    match name {
        "articles" => (LOAD_GENERAL_ARTICLES_R, get(load_general_articles_wrapper)),
        "comments" => (LOAD_ARTICLE_COMMENTS_R, get(load_article_comments_wrapper)),
        "blocks" => (GET_ARTICLE_BLOCKS_R, get(get_article_blocks_wrapper)),
        "manual blocks" => (
            GET_MAN_ARTICLE_BLOCKS_R,
            get(get_man_article_blocks_wrapper),
        ),
        "user articles" => (LOAD_USER_ARTICLES_R, get(load_user_articles_wrapper)),
        "user comments" => (LOAD_USER_COMMENTS_R, get(load_user_comments_wrapper)),
        "bottom" => (LOAD_BOTTOM_ARTICLES_R, get(load_bottom_articles_wrapper)),
        "detail" => (GET_ARTICLE_R, get(get_article_detail_wrapper)),
        "manuals" => (LOAD_MAN_ARTICLES_R, get(load_man_articles_wrapper)),
        "manual" => (GET_MAN_ARTICLE_R, get(get_man_article_detail_wrapper)),
        "guest articles" => (
            LOAD_GENERAL_ARTICLES_R,
            get(load_general_articles_all_guest_wrapper),
        ),
        "guest comments" => (
            LOAD_ARTICLE_COMMENTS_R,
            get(load_article_comments_all_guest_wrapper),
        ),
        "guest blocks" => (
            GET_ARTICLE_BLOCKS_R,
            get(get_article_blocks_all_guest_wrapper),
        ),
        "guest bottom" => (
            LOAD_BOTTOM_ARTICLES_R,
            get(load_bottom_articles_all_guest_wrapper),
        ),
        "guest detail" => (GET_ARTICLE_R, get(get_article_detail_all_guest_wrapper)),
        _ => panic!("{name}"),
    }
}

/// The request to a handler, about an article or a user.
async fn send(name: &str, brdname: &str, query: &str) -> (u16, String) {
    let (route, handler) = route_of(name);
    let target = route
        .replace(":bid", brdname)
        .replace(":aid", ARTICLE)
        .replace("*aid", ARTICLE)
        .replace(":user_id", "teemo");
    let request = TestRequest::new(Method::GET, &format!("{target}?{query}"));
    let response = request
        .header("Cookie", "over18=1")
        .send(route, handler)
        .await;
    (response.status.as_u16(), response.body)
}

#[test]
fn a_list_refuses_a_limit_that_is_not_valid() {
    let _state = setup_test();
    block_on(async {
        store_users_and_boards().await;
        for name in [
            "articles",
            "comments",
            "blocks",
            "manual blocks",
            "user articles",
            "user comments",
            "guest articles",
            "guest comments",
            "guest blocks",
        ] {
            for limit in ["-1", "0", "201", "4611686018427387904"] {
                let (status, body) = send(name, "WhoAmI", &format!("limit={limit}")).await;
                assert_eq!(status, 400, "{name} {limit}");
                assert!(body.contains("invalid limit"), "{name} {limit}: {body}");
            }
        }
        let query = "limit=201&title=a";
        assert_eq!(send("articles", "WhoAmI", query).await.0, 400);
    });
}

const ON_A_BOARD: [&str; 8] = [
    "articles",
    "comments",
    "blocks",
    "manual blocks",
    "bottom",
    "detail",
    "manuals",
    "manual",
];

#[test]
fn an_unknown_board_is_not_found() {
    let _state = setup_test();
    block_on(async {
        for name in ON_A_BOARD {
            assert_eq!(send(name, "NoSuchBoard", "").await.0, 404, "{name}");
        }
        assert_eq!(send("articles", "NoSuchBoard", "title=a").await.0, 404);
    });
}

#[test]
fn everybody_gets_only_the_popular_boards() {
    let _state = setup_test();
    let _all_guest = enable_all_guest_mode();
    block_on(async {
        seed_ptt_web_board("SYSOP", "不熱門", 10, false).await;
        for name in [
            "guest articles",
            "guest comments",
            "guest blocks",
            "guest bottom",
            "guest detail",
        ] {
            let (status, body) = send(name, "SYSOP", "").await;
            assert_eq!(status, 403, "{name}");
            assert!(body.contains("not popular"), "{name}: {body}");
        }
        assert_eq!(send("guest articles", "SYSOP", "title=a").await.0, 403);
    });
}

/// The value of `key` in every item of a list.
fn values(list: &serde_json::Value, key: &str) -> Vec<String> {
    let list = list["list"].as_array().unwrap();
    list.iter().map(|each| each[key].to_string()).collect()
}

#[test]
fn the_pages_of_a_list_have_everything_once() {
    let _state = setup_test();
    block_on(async {
        store_users_and_boards().await;
        store_posts("WhoAmI", WHO_AM_I, false).await;
        store_posts("SYSOP", "1_SYSOP", false).await;
        // Its comments are stored when it is loaded.
        assert_eq!(send("detail", "WhoAmI", "").await.0, 200);

        for (name, key, search, number) in [
            ("articles", "aid", "", 7),
            ("articles", "aid", "&title=特殊", 2),
            ("comments", "cid", "", 3),
            ("user articles", "url", "", 2),
        ] {
            let search = search.replace("特殊", "%E7%89%B9%E6%AE%8A");
            let mut newest_first = Vec::new();
            for is_descending in [true, false] {
                let query = format!("desc={is_descending}{search}");
                let get = async |limit: usize, start_idx: &str| -> serde_json::Value {
                    let query = format!("{query}&limit={limit}&start_idx={start_idx}");
                    let (status, body) = send(name, "WhoAmI", &query).await;
                    assert_eq!(status, 200, "{name} {body}");
                    serde_json::from_str(&body).unwrap()
                };
                let mut everything = values(&get(200, "").await, key);
                assert_eq!(everything.len(), number, "{name}");
                for limit in 1..=number {
                    let (mut pages, mut start_idx) = (Vec::new(), String::new());
                    for _ in 0..number {
                        let page = get(limit, &start_idx).await;
                        pages.extend(values(&page, key));
                        start_idx = page["next_idx"].as_str().unwrap().to_string();
                        if start_idx.is_empty() {
                            break;
                        }
                    }
                    assert_eq!(start_idx, "", "{name} {query} {limit}");
                    assert_eq!(pages, everything, "{name} {query} {limit}");
                }
                if is_descending {
                    newest_first = everything;
                } else {
                    everything.reverse();
                    assert_eq!(everything, newest_first, "{name}");
                }
            }
        }
    });
}
