use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::types::NanoTS;

#[test]
fn test_update_man_article_content_info() {
    let t = go_test!("TestUpdateManArticleContentInfo");
    let _state = setup_test();

    let info = ManArticleContentInfo {
        content_md5: "contentMD5".into(),
        content_id: "contentID".into(),
        content_update_nano_ts: NanoTS(1234567890000000000),
        ..Default::default()
    };
    for expected in [Ok(()), Err(ERR_NO_MATCH)] {
        t.run_async("", async {
            let (board, article) = ("10_WhoAmI".into(), "D1D2/M.1234567890.A.ABC".into());
            let result = update_man_article_content_info(&board, &article, &info).await;
            assert_eq!(result, expected);
            let got = get_man_article_content_info(&board, &article, true).await;
            let expected = ManArticleContentInfo {
                // The content of no blocks is empty, but not nil.
                content: vec![].into(),
                ..info.clone()
            };
            assert_eq!(got, Ok(Some(expected)));
        });
    }
}
