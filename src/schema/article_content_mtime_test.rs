use super::article_content_info_test::store_content_info;
use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::testutil::block_on;
use crate::types::NanoTS;

#[test]
fn test_update_article_content_mtime() {
    let t = go_test!("TestUpdateArticleContentMTime");
    let _state = setup_test();

    block_on(store_content_info());

    let content_mtime = ArticleContentMTime {
        content_mtime: NanoTS(1234567890000000000),
        ..Default::default()
    };
    let cases = [
        ("board1", "article1", Err(ERR_NO_MATCH), None),
        ("board0", "article0", Ok(()), Some(&content_mtime)),
        (
            "board0",
            "article0",
            Err(ERR_NO_MATCH),
            Some(&content_mtime),
        ),
    ];
    for (board_id, article_id, result, expected) in cases {
        t.run_async("", async {
            let (board, article) = (board_id.into(), article_id.into());
            let mtime = NanoTS(1234567890000000000);
            let got = update_article_content_mtime(&board, &article, mtime).await;
            assert_eq!(got, result);
            let got = get_article_content_mtime(&board, &article).await;
            assert_eq!(got.unwrap().as_ref(), expected);
        });
    }
}
