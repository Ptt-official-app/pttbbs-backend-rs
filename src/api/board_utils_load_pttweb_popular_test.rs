use super::ptt_web_test::{CLASS_5, FakePttWeb, HOT_BOARDS, use_brdname_lists};
use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::schema::{
    BoardSummary, get_board_lemmy_info, get_board_summary, get_popular_board_summaries,
    new_board_summary_from_ptt_web, update_board_summaries,
};
use crate::testutil::block_on;
use crate::testutil::http_server::{Answer, HttpServer};
use crate::types::{NanoTS, PTTWEB_HOTBOARD_URL, now_nano_ts};

const HOT_BOARDS_PATH: &str = "/bbs/HotBoards.html";

#[test]
fn test_try_load_ptt_web_popular_boards_fetch_failure_keeps_popular_boards() {
    let t = go_test!("TestTryLoadPttWebPopularBoards_fetchFailureKeepsPopularBoards");
    for (name, status_code, page) in [
        ("server error", 500, "boom\n"),
        (
            "page without boards",
            200,
            "<html><body>maintenance</body></html>",
        ),
    ] {
        t.run(name, || {
            let _state = setup_test();
            let server = HttpServer::start(move |_| Answer::new(status_code, page));
            let previous = PTTWEB_HOTBOARD_URL.replace(server.url.clone());
            let now = now_nano_ts();
            let board = new_board_summary_from_ptt_web(
                "test1",
                "title",
                "◎",
                "class",
                1,
                1,
                NanoTS(1),
                false,
                now,
                now,
            );
            block_on(async {
                update_board_summaries(&[board.unwrap()], now)
                    .await
                    .unwrap();
                let loaded = try_load_ptt_web_popular_boards(&Context::default()).await;
                loaded.unwrap_err();
                assert_eq!(popular_brdnames().await, ["test1"]);
            });
            PTTWEB_HOTBOARD_URL.set(previous);
        });
    }
}

/// Stores a board with a fresh over18 cache and a Lemmy community, so loading it neither fetches the
/// pttweb board index nor calls Lemmy.
async fn seed_known_board(brdname: &str, is_over18: bool, lemmy_id: isize, is_popular: bool) {
    let now = now_nano_ts();
    let update_nano_ts = NanoTS(now.0 - 1_000_000_000);
    let board = BoardSummary {
        bboard_id: brdname.into(),
        brdname: brdname.into(),
        is_popular,
        is_over18,
        is_over18_update_nano_ts: now,
        lemmy_id,
        lemmy_update_ns: now,
        update_nano_ts,
        ..Default::default()
    };
    update_board_summaries(&[board], update_nano_ts)
        .await
        .unwrap();
}

async fn popular_brdnames() -> Vec<String> {
    let boards = get_popular_board_summaries().await.unwrap();
    boards.into_iter().map(|each| each.brdname).collect()
}

async fn load() -> Vec<BoardSummary> {
    let c = Context::default();
    try_load_ptt_web_popular_boards(&c).await.unwrap()
}

#[test]
fn test_try_load_ptt_web_popular_boards_stores_parsed_hot_boards() {
    let _t = go_test!("TestTryLoadPttWebPopularBoards_storesParsedHotBoards");
    let _state = setup_test();
    let _ptt_web = FakePttWeb::start(&[(HOT_BOARDS_PATH, HOT_BOARDS)]);
    use_brdname_lists(&[], &["HatePolitics"]);
    block_on(async {
        seed_known_board("Gossiping", true, 101, false).await;
        seed_known_board("C_Chat", false, 102, false).await;

        assert_eq!(load().await.len(), 2);

        let gossiping_id = "Gossiping".into();
        let gossiping = get_board_summary(&gossiping_id).await.unwrap().unwrap();
        assert_eq!(gossiping.title, "[老八] 八卦文學獎");
        assert_eq!(gossiping.category, "綜合");
        assert_eq!(gossiping.n_user, 4140);
        assert_eq!(gossiping.board_type, "◎");
        assert!(gossiping.is_popular);
        assert!(gossiping.is_over18);
        let lemmy_info = get_board_lemmy_info(&gossiping_id).await.unwrap();
        assert_eq!(lemmy_info.unwrap().lemmy_id, 101);
    });
}

#[test]
fn test_try_load_ptt_web_popular_boards_skips_black_listed_board() {
    let _t = go_test!("TestTryLoadPttWebPopularBoards_skipsBlackListedBoard");
    let _state = setup_test();
    let _ptt_web = FakePttWeb::start(&[(HOT_BOARDS_PATH, HOT_BOARDS)]);
    use_brdname_lists(&[], &["HatePolitics"]);
    block_on(async {
        seed_known_board("Gossiping", true, 101, false).await;
        seed_known_board("C_Chat", false, 102, false).await;
        seed_known_board("HatePolitics", false, 103, false).await;
        load().await;
        assert_eq!(popular_brdnames().await, ["Gossiping", "C_Chat"]);
    });
}

#[test]
fn test_try_load_ptt_web_popular_boards_unmarks_boards_no_longer_hot() {
    let _t = go_test!("TestTryLoadPttWebPopularBoards_unmarksBoardsNoLongerHot");
    let _state = setup_test();
    let _ptt_web = FakePttWeb::start(&[(HOT_BOARDS_PATH, HOT_BOARDS)]);
    use_brdname_lists(&[], &["HatePolitics"]);
    block_on(async {
        seed_known_board("Gossiping", true, 101, false).await;
        seed_known_board("C_Chat", false, 102, false).await;
        seed_known_board("WasHot", false, 104, true).await;
        load().await;
        assert!(!popular_brdnames().await.contains(&"WasHot".into()));
    });
}

#[test]
fn test_try_load_ptt_web_popular_boards_adds_white_listed_board_from_class_page() {
    let _t = go_test!("TestTryLoadPttWebPopularBoards_addsWhiteListedBoardFromClassPage");
    let _state = setup_test();
    let _ptt_web = FakePttWeb::start(&[(HOT_BOARDS_PATH, HOT_BOARDS), ("/cls/5", CLASS_5)]);
    // Gossiping is both a hot board and a white-listed board, and must appear only once.
    use_brdname_lists(&[("Stock", 5), ("Gossiping", 5)], &["HatePolitics"]);
    block_on(async {
        seed_known_board("Gossiping", true, 101, false).await;
        seed_known_board("C_Chat", false, 102, false).await;
        seed_known_board("Stock", false, 105, false).await;

        let boards: Vec<String> = load().await.into_iter().map(|each| each.brdname).collect();
        assert_eq!(boards, ["Gossiping", "C_Chat", "Stock"]);
        assert_eq!(popular_brdnames().await, ["Gossiping", "C_Chat", "Stock"]);
        let stock = get_board_summary(&"Stock".into()).await.unwrap().unwrap();
        assert_eq!(stock.title, "[股票] 股票板");
    });
}

#[test]
fn a_failed_class_page_keeps_the_popular_boards() {
    let _state = setup_test();
    let _ptt_web = FakePttWeb::start(&[(HOT_BOARDS_PATH, HOT_BOARDS)]);
    use_brdname_lists(&[("Stock", 5)], &["HatePolitics"]);
    block_on(async {
        seed_known_board("Gossiping", true, 101, false).await;
        seed_known_board("C_Chat", false, 102, false).await;
        seed_known_board("WasHot", false, 104, true).await;
        let loaded = try_load_ptt_web_popular_boards(&Context::default()).await;
        assert_eq!(loaded.unwrap_err(), ERR_INVALID_STATUS_CODE);
        assert_eq!(popular_brdnames().await, ["WasHot"]);
    });
}
