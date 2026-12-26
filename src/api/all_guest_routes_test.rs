use axum::http::Method;
use axum::routing::get;

use super::articles_testinit::*;
use super::ptt_web_test::use_brdname_lists;
use super::testinit::{TestRequest, TestResponse, enable_all_guest_mode, setup_test};
use super::*;
use crate::apitypes::{BoardDetail, BoardSummary, FArticleID};
use crate::gocompat::GoString;
use crate::schema::{new_board_summary_from_ptt_web, update_board_summaries};
use crate::testutil::block_on;
use crate::types::{NanoTS, now_nano_ts};
use crate::{go_struct, go_test};

/// `seedPttWebBoard` stores a board in the form written by the pttweb loader.
pub async fn seed_ptt_web_board(brdname: &str, title: &str, n_user: isize, is_popular: bool) {
    let now = now_nano_ts();
    let board = new_board_summary_from_ptt_web(
        brdname,
        title,
        "◎",
        "嘰哩",
        n_user,
        0,
        NanoTS(0),
        false,
        now,
        now,
    );
    let mut board = board.unwrap();
    board.is_popular = is_popular;
    update_board_summaries(&[board], now).await.unwrap();
}

#[test]
fn test_index_wrapper_echoes_query_params_as_data() {
    let _t = go_test!("TestIndexWrapper_echoesQueryParamsAsData");
    let _state = setup_test();
    let _all_guest = enable_all_guest_mode();

    let request = TestRequest::get(INDEX_R, &IndexParams { r#in: 3 });
    let response = block_on(request.send(INDEX_R, get(index_wrapper)));

    assert_eq!(response.status, 200, "{}", response.body);
    assert_eq!(response.body, r#"{"data":{"in":3}}"#);
}

#[test]
fn test_get_user_id_all_guest_wrapper_returns_guest() {
    let _t = go_test!("TestGetUserIDAllGuestWrapper_returnsGuest");
    let _state = setup_test();
    let _all_guest = enable_all_guest_mode();

    let request = TestRequest::get(GET_USER_ID_R, &NoParams::default());
    let response = request.send(GET_USER_ID_R, get(get_user_id_all_guest_wrapper));
    let response = block_on(response);

    assert_eq!(response.status, 200, "{}", response.body);
    assert_eq!(response.body, r#"{"user_id":"guest","tokenuser":"guest"}"#);
}

#[test]
fn test_load_popular_boards_all_guest_wrapper_lists_only_popular_boards_by_n_user_desc() {
    let _t = go_test!("TestLoadPopularBoardsAllGuestWrapper_listsOnlyPopularBoardsByNUserDesc");
    let _state = setup_test();
    let _all_guest = enable_all_guest_mode();

    let response = block_on(async {
        seed_ptt_web_board("Stock", "[股票] 股票板", 1176, true).await;
        seed_ptt_web_board("Gossiping", "[老八] 八卦", 4140, true).await;
        seed_ptt_web_board("WhoAmI", "呵呵，猜猜我是誰！", 9999, false).await;
        let request = TestRequest::get(LOAD_POPULAR_BOARDS_R, &NoParams {});
        let handler = get(load_popular_boards_all_guest_wrapper);
        request.send(LOAD_POPULAR_BOARDS_R, handler).await
    });

    assert_eq!(response.status, 200, "{}", response.body);
    let got: LoadPopularBoardsResult = response.json();
    let [gossiping, stock] = &*got.list else {
        panic!("{got:?}");
    };
    assert_eq!(gossiping.fboard_id.0, "Gossiping");
    assert_eq!(gossiping.url, "/board/Gossiping/articles");
    assert_eq!(stock.fboard_id.0, "Stock");
    assert_eq!(got.token_user.0, "guest");
}

const WHO_AM_I: &str = "呵呵，猜猜我是誰！";
const NOT_POPULAR: &str = r#"{"Msg":"board not popular","tokenuser":""}"#;

fn get_who_am_i(is_popular: bool, fields: &str) -> TestResponse {
    let params = GetBoardDetailParamsOfTest {
        fields: fields.into(),
    };
    block_on(async {
        seed_ptt_web_board("WhoAmI", WHO_AM_I, 10, is_popular).await;
        let request = TestRequest::get("/board/WhoAmI", &params);
        let handler = get(get_board_detail_all_guest_wrapper);
        request.send(GET_BOARD_DETAIL_R, handler).await
    })
}

go_struct! {
    /// The params of the handler have no name for a query string.
    #[derive(Debug, Clone, PartialEq)]
    pub struct GetBoardDetailParamsOfTest {
        pub fields: String => Fields url:"fields,omitempty";
    }
}

#[test]
fn test_get_board_detail_all_guest_wrapper_returns_popular_board() {
    let _t = go_test!("TestGetBoardDetailAllGuestWrapper_returnsPopularBoard");
    let _state = setup_test();
    let _all_guest = enable_all_guest_mode();

    let response = get_who_am_i(true, "");

    assert_eq!(response.status, 200, "{}", response.body);
    let got: BoardDetail = response.json();
    assert_eq!(got.fboard_id.0, "WhoAmI");
    assert_eq!(got.title, WHO_AM_I);
    assert_eq!(got.token_user.0, "guest");
}

#[test]
fn test_get_board_detail_all_guest_wrapper_fields_query_limits_returned_fields() {
    let _t = go_test!("TestGetBoardDetailAllGuestWrapper_fieldsQueryLimitsReturnedFields");
    let _state = setup_test();
    let _all_guest = enable_all_guest_mode();

    let response = get_who_am_i(true, "title");

    assert_eq!(response.status, 200, "{}", response.body);
    let got: BoardDetail = response.json();
    assert_eq!(got.title, WHO_AM_I);
    assert_eq!(got.brdname, "");
    assert_eq!(got.n_user, 0);
}

#[test]
fn test_get_board_detail_all_guest_wrapper_rejects_non_popular_board() {
    let _t = go_test!("TestGetBoardDetailAllGuestWrapper_rejectsNonPopularBoard");
    let _state = setup_test();
    let _all_guest = enable_all_guest_mode();

    let response = get_who_am_i(false, "");

    assert_eq!(response.status, 403, "{}", response.body);
    assert_eq!(response.body, NOT_POPULAR);
}

#[test]
fn test_get_board_detail_all_guest_wrapper_allows_white_listed_non_popular_board() {
    let _t = go_test!("TestGetBoardDetailAllGuestWrapper_allowsWhiteListedNonPopularBoard");
    let _state = setup_test();
    let _all_guest = enable_all_guest_mode();
    use_brdname_lists(&[("WhoAmI", 5)], &[]);

    let response = get_who_am_i(false, "");

    assert_eq!(response.status, 200, "{}", response.body);
}

#[test]
fn test_get_board_detail_all_guest_wrapper_rejects_black_listed_popular_board() {
    let _t = go_test!("TestGetBoardDetailAllGuestWrapper_rejectsBlackListedPopularBoard");
    let _state = setup_test();
    let _all_guest = enable_all_guest_mode();
    use_brdname_lists(&[], &["WhoAmI"]);

    let response = get_who_am_i(true, "");

    assert_eq!(response.status, 403, "{}", response.body);
    assert_eq!(response.body, NOT_POPULAR);
}

#[test]
fn test_get_board_summary_all_guest_wrapper_returns_popular_board() {
    let _t = go_test!("TestGetBoardSummaryAllGuestWrapper_returnsPopularBoard");
    let _state = setup_test();
    let _all_guest = enable_all_guest_mode();

    let response = block_on(async {
        seed_ptt_web_board("WhoAmI", WHO_AM_I, 10, true).await;
        let request = TestRequest::get("/board/WhoAmI/summary", &GetBoardSummaryParams {});
        let handler = get(get_board_summary_all_guest_wrapper);
        request.send(GET_BOARD_SUMMARY_R, handler).await
    });

    assert_eq!(response.status, 200, "{}", response.body);
    let got: BoardSummary = response.json();
    assert_eq!(got.fboard_id.0, "WhoAmI");
    assert_eq!(got.url, "/board/WhoAmI/articles");
    assert_eq!(got.token_user.0, "guest");
}

async fn seed_who_am_i() {
    seed_ptt_web_board("WhoAmI", WHO_AM_I, 10, true).await;
    store_posts("WhoAmI", "WhoAmI", false).await;
}

#[test]
fn test_load_general_articles_all_guest_wrapper_applies_limit_and_order_from_query() {
    let _t = go_test!("TestLoadGeneralArticlesAllGuestWrapper_appliesLimitAndOrderFromQuery");
    let _state = setup_test();
    let _all_guest = enable_all_guest_mode();
    block_on(async {
        seed_who_am_i().await;
        let params = LoadGeneralArticlesParams {
            max: 1,
            descending: true,
            ..Default::default()
        };
        let request = TestRequest::get("/board/WhoAmI/articles", &params);
        let handler = get(load_general_articles_all_guest_wrapper);
        let response = request.send(LOAD_GENERAL_ARTICLES_R, handler).await;
        assert_eq!(response.status, 200, "{}", response.body);
        let got: LoadGeneralArticlesResult = response.json();
        assert_eq!(got.list.len(), 1);
        let article = got.list[0].as_ref().unwrap();
        assert_eq!(article.article_id, FArticleID::from("M.1608388506.A.85D"));
        assert!(!article.editable);
        assert_ne!(got.next_idx, "");
        assert_eq!(got.token_user, guest_id());
    });
}

#[test]
fn test_load_general_articles_all_guest_wrapper_invalid_query_returns_400() {
    let _t = go_test!("TestLoadGeneralArticlesAllGuestWrapper_invalidQueryReturns400");
    let _state = setup_test();
    let _all_guest = enable_all_guest_mode();
    let request = TestRequest::new(Method::GET, "/board/WhoAmI/articles?limit=abc");
    let handler = get(load_general_articles_all_guest_wrapper);
    let response = block_on(request.send(LOAD_GENERAL_ARTICLES_R, handler));
    assert_eq!(response.status, 400, "{}", response.body);
}

#[test]
fn test_load_bottom_articles_all_guest_wrapper_lists_bottom_articles() {
    let _t = go_test!("TestLoadBottomArticlesAllGuestWrapper_listsBottomArticles");
    let _state = setup_test();
    let _all_guest = enable_all_guest_mode();
    block_on(async {
        seed_ptt_web_board("WhoAmI", WHO_AM_I, 10, true).await;
        store_posts("WhoAmI", "WhoAmI", true).await;
        let request = TestRequest::new(Method::GET, "/board/WhoAmI/articles/bottom");
        let handler = get(load_bottom_articles_all_guest_wrapper);
        let response = request.send(LOAD_BOTTOM_ARTICLES_R, handler).await;
        assert_eq!(response.status, 200, "{}", response.body);
        let got: LoadBottomArticlesResult = response.json();
        let article = got.list[0].as_ref().unwrap();
        assert_eq!(article.article_id, FArticleID::from("M.1234560000.A.081"));
        assert!(!article.editable);
    });
}

#[test]
fn test_get_article_detail_all_guest_wrapper_returns_article_content() {
    let _t = go_test!("TestGetArticleDetailAllGuestWrapper_returnsArticleContent");
    let _state = setup_test();
    let _all_guest = enable_all_guest_mode();
    block_on(async {
        store_users().await;
        seed_who_am_i().await;
        let request = TestRequest::new(Method::GET, "/board/WhoAmI/article/M.1608386280.A.BC9");
        let handler = get(get_article_detail_all_guest_wrapper);
        let response = request.send(GET_ARTICLE_R, handler).await;
        assert_eq!(response.status, 200, "{}", response.body);
        let got: GetArticleDetailResult = response.json();
        assert_eq!(got.article_id, FArticleID::from("M.1608386280.A.BC9"));
        assert_eq!(got.brdname, "WhoAmI");
        let content = lines_in(&content_var("testContent3Utf8"), 4..);
        assert_eq!(got.content, content_as_json(&content));
        assert_eq!(got.token_user, guest_id());
    });
}

async fn get_blocks(path: &str, params: &GetArticleBlocksParams) -> TestResponse {
    let handler = get(get_article_blocks_all_guest_wrapper);
    let request = TestRequest::get(path, params);
    request.send(GET_ARTICLE_BLOCKS_R, handler).await
}

#[test]
fn test_get_article_blocks_all_guest_wrapper_returns_article_content() {
    let _t = go_test!("TestGetArticleBlocksAllGuestWrapper_returnsArticleContent");
    let _state = setup_test();
    let _all_guest = enable_all_guest_mode();
    block_on(async {
        seed_who_am_i().await;
        let path = "/board/WhoAmI/articleblocks/M.1608386280.A.BC9";
        let response = get_blocks(path, &GetArticleBlocksParams::new()).await;
        assert_eq!(response.status, 200, "{}", response.body);
        let got: GetArticleBlocksResult = response.json();
        assert_eq!(got.title, "測試一下特殊字～");
        let content = lines_in(&content_var("testContent3Utf8"), 4..);
        assert_eq!(got.content, content_as_json(&content));
        assert_eq!(got.token_user, guest_id());
    });
}

#[test]
fn test_get_article_blocks_all_guest_wrapper_follows_next_idx_to_next_page() {
    let _t = go_test!("TestGetArticleBlocksAllGuestWrapper_followsNextIdxToNextPage");
    let _state = setup_test();
    let _all_guest = enable_all_guest_mode();
    block_on(async {
        seed_who_am_i().await;
        // the content of this article spans more than one block.
        let path = "/board/WhoAmI/articleblocks/M.1607202240.A.30D";
        let load = async |start_idx: &str, max| -> GetArticleBlocksResult {
            let params = GetArticleBlocksParams {
                start_idx: start_idx.into(),
                max,
            };
            let response = get_blocks(path, &params).await;
            assert_eq!(response.status, 200, "{}", response.body);
            response.json()
        };
        let whole_article = load("", 100).await;
        let first_page = load("", 1).await;
        assert_ne!(first_page.next_idx, "");
        let second_page = load(&first_page.next_idx, 100).await;
        assert_eq!(second_page.next_idx, "");
        assert!(!second_page.content.is_empty());
        let both = [&first_page.content[..], &second_page.content[..]].concat();
        assert_eq!(whole_article.content[..], both);
    });
}

#[test]
fn test_get_article_blocks_all_guest_wrapper_malformed_start_idx_returns_400() {
    let _t = go_test!("TestGetArticleBlocksAllGuestWrapper_malformedStartIdxReturns400");
    let _state = setup_test();
    let _all_guest = enable_all_guest_mode();
    block_on(async {
        seed_who_am_i().await;
        let params = GetArticleBlocksParams {
            start_idx: "not-an-idx".into(),
            max: 1,
        };
        let path = "/board/WhoAmI/articleblocks/M.1608386280.A.BC9";
        let response = get_blocks(path, &params).await;
        assert_eq!(response.status, 400, "{}", response.body);
    });
}

#[test]
fn test_load_article_comments_all_guest_wrapper_lists_comments() {
    let _t = go_test!("TestLoadArticleCommentsAllGuestWrapper_listsComments");
    let _state = setup_test();
    let _all_guest = enable_all_guest_mode();
    block_on(async {
        store_users().await;
        seed_who_am_i().await;
        // comments are parsed and stored when the article content is loaded.
        let request = TestRequest::new(Method::GET, "/board/WhoAmI/article/M.1607937174.A.081");
        let handler = get(get_article_detail_all_guest_wrapper);
        let response = request.send(GET_ARTICLE_R, handler).await;
        assert_eq!(response.status, 200, "{}", response.body);

        let path = "/board/WhoAmI/article/M.1607937174.A.081/comments";
        let request = TestRequest::get(path, &LoadArticleCommentsParams::new());
        let handler = get(load_article_comments_all_guest_wrapper);
        let response = request.send(LOAD_ARTICLE_COMMENTS_R, handler).await;
        assert_eq!(response.status, 200, "{}", response.body);
        let got: LoadArticleCommentsResult = response.json();
        assert_eq!(
            got.list[0].as_ref().unwrap().owner,
            GoString::from("chhsiao123")
        );
        assert_eq!(got.token_user, guest_id());
    });
}
