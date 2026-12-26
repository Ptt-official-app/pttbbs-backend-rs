use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::mand::Entry;
use crate::testutil::block_on;
use crate::types::NanoTS;

/// Two articles of a level. `prefix` is the path of the level.
pub(super) fn man_article_summaries(level_idx: &str, prefix: &str) -> [ManArticleSummary; 2] {
    let summary = |article_id: &str, title: &str, idx| ManArticleSummary {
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
        summary("M.1234567890.A.ABC", "這是 title", 0),
        summary("M.1234567890.A.ABD", "這是 title-2", 1),
    ]
}

#[test]
fn test_new_man_article_summary_from_pb() {
    let t = go_test!("TestNewManArticleSummaryFromPB");
    t.run("", || {
        let entry = Entry {
            path: "M.1234567890.A.ABC".into(),
            title: "這是 title".into(),
            is_dir: false,
            ..Default::default()
        };
        let (board, level) = ("10_WhoAmI".into(), "".into());
        let update_nano_ts = NanoTS(1234567890000000000);
        let got = new_man_article_summary_from_pb(&entry, &board, &level, update_nano_ts, 0);
        let [expected, _] = man_article_summaries("", "");
        assert_eq!(got, expected);
    });
}

#[test]
fn test_update_man_article_summaries() {
    let t = go_test!("TestUpdateManArticleSummaries");
    let _state = setup_test();
    let summaries = man_article_summaries("", "");
    for _ in 0..2 {
        t.run_async("", async {
            let update_nano_ts = NanoTS(1234567890000000000);
            let result = update_man_article_summaries(&summaries, update_nano_ts).await;
            assert_eq!(result, Ok(()));
            let got = get_man_article_summaries(&"10_WhoAmI".into(), &"".into()).await;
            assert_eq!(got.unwrap()[..], summaries);
        });
    }
}

#[test]
fn test_remove_man_article_summaries() {
    let t = go_test!("TestRemoveManArticleSummaries");
    let _state = setup_test();
    let summaries = man_article_summaries("", "");
    let update_nano_ts = NanoTS(1234567890000000000);
    block_on(update_man_article_summaries(&summaries, update_nano_ts)).unwrap();

    t.run_async("", async {
        let (board, level) = ("10_WhoAmI".into(), "".into());
        let result = remove_man_article_summaries(&board, &level, 1).await;
        assert_eq!(result, Ok(()));
        let got = get_man_article_summaries(&board, &level).await;
        assert_eq!(got.unwrap()[..], summaries[..1]);
    });
}
