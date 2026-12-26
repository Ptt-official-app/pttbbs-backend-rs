use super::testinit::*;
use super::*;
use crate::go_test;
use crate::testutil::block_on;
use crate::types::now_nano_ts;

#[test]
fn test_load_article_details_fetches_content_of_changed_articles() {
    let _t = go_test!("TestLoadArticleDetails_fetchesContentOfChangedArticles");
    let _state = setup_test();
    block_on(async {
        seed_who_am_i_board().await;
        load_general_articles_core_ptt(&who_am_i(), "", now_nano_ts())
            .await
            .unwrap();
        assert_eq!(stored_article("1VrooM21").await.content_md5, "");

        load_article_details().await.unwrap();

        assert_ne!(stored_article("1VrooM21").await.content_md5, "");
    });
}
