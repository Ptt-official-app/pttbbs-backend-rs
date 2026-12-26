use super::man_article_summary_test::man_article_summaries;
use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::types::NanoTS;

#[test]
fn test_update_man_article_content_mtime() {
    let t = go_test!("TestUpdateManArticleContentMTime");
    let _state = setup_test();

    let nano_ts = NanoTS(1234567890000000000);
    let [summary, _] = man_article_summaries("D1D2", "D1D2/");
    let content_mtime = ManArticleContentMTime {
        content_mtime: nano_ts,
        ..Default::default()
    };
    let cases = [
        (None, Err(ERR_NO_MATCH), None),
        (Some(summary), Ok(()), Some(content_mtime)),
    ];
    for (summary, result, expected) in cases {
        t.run_async("", async {
            if let Some(summary) = summary {
                let stored = update_man_article_summaries(&[summary], nano_ts).await;
                stored.unwrap();
            }
            let (board, article) = ("10_WhoAmI".into(), "D1D2/M.1234567890.A.ABC".into());
            let got = update_man_article_content_mtime(&board, &article, nano_ts).await;
            assert_eq!(got, result);
            let got = get_man_article_content_mtime(&board, &article).await;
            assert_eq!(got, Ok(expected));
        });
    }
}
