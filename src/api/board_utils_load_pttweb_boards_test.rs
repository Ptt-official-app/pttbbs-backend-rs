use std::time::{Duration, Instant};

use super::ptt_web_test::{FakePttWeb, NORMAL_INDEX, OVER18_INDEX};
use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::schema::{get_board_summary, new_board_summary_from_ptt_web, update_board_summaries};
use crate::testutil::block_on;
use crate::types::{NanoTS, now_nano_ts};

async fn update_test1(is_over18: bool, is_over18_update_nano_ts: NanoTS, update_nano_ts: NanoTS) {
    let board = new_board_summary_from_ptt_web(
        "test1",
        "title",
        "◎",
        "class",
        1,
        1,
        NanoTS(1),
        is_over18,
        is_over18_update_nano_ts,
        update_nano_ts,
    );
    let boards = [board.unwrap()];
    update_board_summaries(&boards, update_nano_ts)
        .await
        .unwrap();
}

#[test]
fn test_load_ptt_web_boards_get_is_over18_cache_hit_keeps_timestamp() {
    let _t = go_test!("Test_loadPttWebBoardsGetIsOver18_cacheHitKeepsTimestamp");
    let _state = setup_test();
    block_on(async {
        let now = now_nano_ts();
        let stored = NanoTS(now.0 - REFRESH_IS_OVER18_NANO_TS.0 / 2);
        update_test1(true, stored, stored).await;

        // within the refresh window: served from the db, no request to pttweb.
        let got = load_ptt_web_boards_get_is_over18("test1", now).await;
        assert_eq!(got, Ok((true, stored)));

        // the stored timestamp must survive the hourly board update, otherwise the cache never expires.
        update_test1(true, stored, now).await;
        let got = get_board_summary(&"test1".into()).await.unwrap().unwrap();
        assert_eq!(got.is_over18_update_nano_ts, stored);
        assert_eq!(got.update_nano_ts, now);
    });
}

#[test]
fn test_load_ptt_web_boards_get_is_over18_detects_over18_redirect_script() {
    let _t = go_test!("TestLoadPttWebBoardsGetIsOver18_detectsOver18RedirectScript");
    let _state = setup_test();
    let _ptt_web = FakePttWeb::start(&[("/bbs/Gossiping/index.html", OVER18_INDEX)]);
    let now = now_nano_ts();
    let got = block_on(load_ptt_web_boards_get_is_over18("Gossiping", now));
    assert_eq!(got, Ok((true, now)));
}

#[test]
fn test_load_ptt_web_boards_get_is_over18_normal_board_is_not_over18() {
    let _t = go_test!("TestLoadPttWebBoardsGetIsOver18_normalBoardIsNotOver18");
    let _state = setup_test();
    let _ptt_web = FakePttWeb::start(&[("/bbs/Stock/index.html", NORMAL_INDEX)]);
    let now = now_nano_ts();
    let got = block_on(load_ptt_web_boards_get_is_over18("Stock", now));
    assert_eq!(got, Ok((false, now)));
}

#[test]
fn an_outdated_cache_is_not_used() {
    let _state = setup_test();
    let _ptt_web = FakePttWeb::start(&[("/bbs/test1/index.html", NORMAL_INDEX)]);
    block_on(async {
        let now = now_nano_ts();
        let stored = NanoTS(now.0 - REFRESH_IS_OVER18_NANO_TS.0 - 1);
        update_test1(true, stored, stored).await;
        let got = load_ptt_web_boards_get_is_over18("test1", now).await;
        assert_eq!(got, Ok((false, now)));
    });
}

#[test]
fn there_is_a_pause_after_every_index_of_a_board() {
    let _state = setup_test();
    assert_eq!(BOARD_INDEX_INTERVAL.get(), Duration::from_secs(10));
    let _ptt_web = FakePttWeb::start(&[("/bbs/Stock/index.html", NORMAL_INDEX)]);
    let interval = Duration::from_millis(100);
    BOARD_INDEX_INTERVAL.set(interval);
    for (brdname, expected) in [
        ("Stock", Ok(false)),
        ("Missing", Err(ERR_INVALID_STATUS_CODE)),
    ] {
        let start = Instant::now();
        let got = block_on(load_ptt_web_boards_get_is_over18(brdname, NanoTS(1)));
        assert_eq!(got.map(|(is_over18, _)| is_over18), expected);
        assert!(start.elapsed() >= interval, "{brdname}");
    }
}
