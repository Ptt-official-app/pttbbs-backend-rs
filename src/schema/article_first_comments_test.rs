use super::article_content_info_test::store_content_info;
use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::testutil::block_on;
use crate::types::NanoTS;

#[test]
fn test_update_article_first_comments() {
    let t = go_test!("TestUpdateArticleFirstComments");
    let _state = setup_test();

    block_on(store_content_info());

    let first_comments = |article_id: &str, update_nano_ts| ArticleFirstComments {
        bboard_id: "board0".into(),
        article_id: article_id.into(),
        first_comments_md5: "testmd5".into(),
        first_comments_last_time: NanoTS(1234567890000000000),
        first_comments_update_nano_ts: NanoTS(update_nano_ts),
        ..Default::default()
    };
    let cases = [
        (first_comments("article0", 1234567890000000000), Ok(())),
        (
            first_comments("article0", 1234567890000000000),
            Err(ERR_NO_MATCH),
        ),
        (
            first_comments("article1", 1234567890000000000),
            Err(ERR_NO_MATCH),
        ),
        (first_comments("article0", 1234567890000000001), Ok(())),
    ];
    for (first_comments, expected) in cases {
        t.run_async("", async {
            let got = update_article_first_comments(&first_comments).await;
            assert_eq!(got, expected);
        });
    }
}
