use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::testutil::block_on;
use crate::types::{NanoTS, now_nano_ts};

#[test]
fn test_get_article_n_comments_by_article_ids() {
    let t = go_test!("TestGetArticleNCommentsByArticleIDs");
    let _state = setup_test();

    let update_nano_ts = now_nano_ts();
    let summary1 = ArticleSummary {
        bboard_id: "1_test1".into(),
        article_id: "1VrooM21teemo".into(),
        create_time: NanoTS(1607937174000000000),
        mtime: NanoTS(1607937100000000000),
        recommend: 3,
        owner: "teemo".into(),
        title: "再來呢？～".into(),
        money: 12,
        class: "問題".into(),
        update_nano_ts,
        ..Default::default()
    };
    let summary2 = ArticleSummary {
        article_id: "1VrooM21teem2".into(),
        recommend: 4,
        owner: "teem2".into(),
        title: "再來呢2？～".into(),
        money: 15,
        ..summary1.clone()
    };
    block_on(update_article_summaries(
        &[summary1, summary2],
        update_nano_ts,
    ))
    .unwrap();

    t.run_async("", async {
        let ids = vec!["1VrooM21teemo".into(), "1VrooM21teem2".into()].into();
        let mut got = get_article_n_comments_by_article_ids(&"1_test1".into(), &ids)
            .await
            .unwrap();
        got.sort_by(|a, b| a.article_id.cmp(&b.article_id));
        let expected = ["1VrooM21teem2", "1VrooM21teemo"].map(|article_id| ArticleNComments {
            bboard_id: "1_test1".into(),
            article_id: article_id.into(),
            ..Default::default()
        });
        assert_eq!(got.into_vec(), expected);
    });
}
