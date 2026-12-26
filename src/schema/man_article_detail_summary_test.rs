use super::man_article_summary_test::man_article_summaries;
use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::testutil::block_on;
use crate::types::NanoTS;

/// The details of [`man_article_summaries`].
fn details(level_idx: &str, prefix: &str) -> [ManArticleDetailSummary; 2] {
    let detail = |article_id: &str, title: &str, idx| ManArticleDetailSummary {
        bboard_id: "10_WhoAmI".into(),
        level_idx: level_idx.into(),
        article_id: format!("{prefix}{article_id}").as_str().into(),
        create_time: NanoTS(1234567890000000000),
        mtime: NanoTS(1234567890000000000),
        title: title.into(),
        update_nano_ts: NanoTS(1234567890000000000),
        idx,
        ..Default::default()
    };
    [
        detail("M.1234567890.A.ABC", "這是 title", 0),
        detail("M.1234567890.A.ABD", "這是 title-2", 1),
    ]
}

fn store(summaries: &[ManArticleSummary]) {
    let update_nano_ts = NanoTS(1234567890000000000);
    block_on(update_man_article_summaries(summaries, update_nano_ts)).unwrap();
}

#[test]
fn test_get_man_article_detail_summary() {
    let t = go_test!("TestGetManArticleDetailSummary");
    let _state = setup_test();
    store(&man_article_summaries("D1D2", "D1D2/"));

    let ids = ["D1D2/M.1234567890.A.ABC", "D1D2/M.1234567890.A.ABD"];
    for (article_id, expected) in ids.into_iter().zip(details("D1D2", "D1D2/")) {
        t.run_async("", async {
            let got = get_man_article_detail_summary(&"10_WhoAmI".into(), &article_id.into()).await;
            assert_eq!(got, Ok(Some(expected)));
        });
    }
}

#[test]
fn test_get_man_article_detail_summaries() {
    let t = go_test!("TestGetManArticleDetailSummaries");
    let _state = setup_test();
    store(&man_article_summaries("", ""));

    t.run_async("", async {
        let got = get_man_article_detail_summaries(&"10_WhoAmI".into(), &"".into()).await;
        assert_eq!(got.unwrap().into_vec(), details("", ""));
    });
}
