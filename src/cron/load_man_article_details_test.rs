use super::testinit::*;
use super::*;
use crate::go_test;
use crate::schema::{ManArticleDetailSummary, get_man_article_detail_summary};
use crate::testutil::block_on;

async fn stored_man_article() -> ManArticleDetailSummary {
    let article_id = "M.1608386280.A.BC9".into();
    let article = get_man_article_detail_summary(&who_am_i(), &article_id).await;
    article.unwrap().expect("the article is stored")
}

#[test]
fn test_load_man_article_details_fetches_content_of_changed_articles() {
    let _t = go_test!("TestLoadManArticleDetails_fetchesContentOfChangedArticles");
    let _state = setup_test();
    block_on(async {
        seed_who_am_i_board().await;
        load_man_articles().await.unwrap();
        assert_eq!(stored_man_article().await.content_md5, "");

        load_man_article_details().await.unwrap();

        assert_ne!(stored_man_article().await.content_md5, "");
    });
}
