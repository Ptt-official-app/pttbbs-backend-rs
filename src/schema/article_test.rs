use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::gocompat::Slice;
use crate::pttbbs::ptttype::SUBJECT_REPLY;
use crate::testutil::block_on;
use crate::types::NanoTS;

/// The article at the bottom of `board0` in the tests of this package.
pub(super) fn bottom_article() -> ArticleSummaryWithRegex {
    let title_regex = [
        "這",
        "裡",
        "是",
        "八",
        "卦",
        "板",
        "這裡",
        "裡是",
        "是八",
        "八卦",
        "卦板",
        "這裡是",
        "裡是八",
        "是八卦",
        "八卦板",
        "這裡是八",
        "裡是八卦",
        "是八卦板",
        "這裡是八卦",
        "裡是八卦板",
    ];
    ArticleSummaryWithRegex {
        bboard_id: "board0".into(),
        article_id: "1VtW-QXT".into(),
        board_article_id: "board0:1VtW-QXT".into(),
        create_time: NanoTS(1608388506000000000),
        mtime: NanoTS(1608388508000000000),
        recommend: 12,
        owner: "SYSOP".into(),
        full_title: "Re:Re:Re: Fw:[轉錄] [爆卦]這裡是八卦板".into(),
        title: "這裡是八卦板".into(),
        class: "爆卦".into(),
        title_regex: title_regex.map(String::from).into_iter().collect(),
        subject_type: SUBJECT_REPLY,
        idx: "1608388506@1VtW-QXT".into(),
        update_nano_ts: NanoTS(1734567890000000000),
        is_bottom: true,
        ..Default::default()
    }
}

pub(super) fn bottom_article_summary() -> ArticleSummary {
    ArticleSummary {
        bboard_id: "board0".into(),
        article_id: "1VtW-QXT".into(),
        board_article_id: "board0:1VtW-QXT".into(),
        create_time: NanoTS(1608388506000000000),
        mtime: NanoTS(1608388508000000000),
        recommend: 12,
        owner: "SYSOP".into(),
        full_title: "Re:Re:Re: Fw:[轉錄] [爆卦]這裡是八卦板".into(),
        title: "這裡是八卦板".into(),
        class: "爆卦".into(),
        subject_type: SUBJECT_REPLY,
        idx: "1608388506@1VtW-QXT".into(),
        update_nano_ts: NanoTS(1734567890000000000),
        is_bottom: true,
        ..Default::default()
    }
}

#[test]
fn test_reset_article_is_bottom() {
    let t = go_test!("TestResetArticleIsBottom");
    let _state = setup_test();

    let article = ArticleSummaryWithRegex {
        board_article_id: "".into(),
        ..bottom_article()
    };
    let update_nano_ts = NanoTS(1234567890000000000);
    let stored =
        update_article_summary_with_regexes(std::slice::from_ref(&article), update_nano_ts);
    block_on(stored).unwrap();

    t.run_async("", async {
        let board = "board0".into();
        let before = ArticleSummary {
            board_article_id: "".into(),
            ..bottom_article_summary()
        };
        let got = get_bottom_article_summaries(&board).await;
        assert_eq!(got, Ok(vec![before].into()));
        assert_eq!(reset_article_is_bottom(&board).await, Ok(()));
        let got = get_bottom_article_summaries(&board).await;
        assert_eq!(got, Ok(Slice::nil()));
    });
}
