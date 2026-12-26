use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::testutil::block_on;
use crate::types::NanoTS;

#[test]
fn test_update_article_rank() {
    let t = go_test!("TestUpdateArticleRank");
    let _state = setup_test();

    let summary = ArticleSummary {
        bboard_id: "test_board".into(),
        article_id: "test_article".into(),
        ..Default::default()
    };
    let update_nano_ts = NanoTS(1234567890000000000);
    block_on(update_article_summaries(&[summary], update_nano_ts)).unwrap();

    for (diff_rank, expected) in [(2, 2), (3, 5), (-1, 4)] {
        t.run_async("", async {
            let (board, article) = ("test_board".into(), "test_article".into());
            let rank = update_article_rank(&board, &article, diff_rank, update_nano_ts).await;
            assert_eq!(rank, Ok(expected));
            let summary = get_article_summary(&board, &article).await;
            assert_eq!(summary.unwrap().unwrap().rank, expected);
        });
    }
}
