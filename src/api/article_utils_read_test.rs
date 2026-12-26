use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::gocompat::Slice;
use crate::pttbbs::bbs::{ArticleID, ArticleSummary, BBoardID, UUserID};
use crate::pttbbs::types::Time4;
use crate::schema::{
    UserReadArticle, find_user_read_articles, find_user_read_articles_by_board_article_ids,
};
use crate::testutil::block_on;
use crate::types::{now_nano_ts, to_board_article_id};

const ARTICLE_ID: &str = "1VtW-QXT";

async fn read_articles(user_id: &UUserID, board_id: &str) -> Slice<UserReadArticle> {
    let article_ids = vec![ArticleID::from(ARTICLE_ID)].into();
    let board_id = board_id.into();
    let found = find_user_read_articles(user_id, &board_id, &article_ids).await;
    found.unwrap()
}

#[test]
fn test_set_user_read_article() {
    let _t = go_test!("Test_setUserReadArticle");
    let _state = setup_test();
    block_on(async {
        let board_id = BBoardID::from("10_WhoAmI");
        let article_id = ArticleID::from(ARTICLE_ID);
        let update_nano_ts = now_nano_ts();
        let content = vec![].into();

        let user_id = UUserID::from("testuser0");
        set_user_read_article(
            &content,
            &guest_id(),
            &board_id,
            &article_id,
            update_nano_ts,
        )
        .await;
        set_user_read_article(&content, &user_id, &board_id, &article_id, update_nano_ts).await;

        // guest: nothing is persisted, neither with the real nor with the empty board-id.
        for bid in ["10_WhoAmI", ""] {
            let got = read_articles(&guest_id(), bid).await;
            assert!(got.is_empty(), "guest, bid: {bid}");
        }

        // user: stored with the board-id so that the read-state lookups can find it.
        let got = read_articles(&user_id, "10_WhoAmI").await;
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].board_id, board_id);
        let board_article_id = to_board_article_id(&board_id, &article_id);
        assert_eq!(got[0].board_article_id, board_article_id);

        let ids = vec![board_article_id].into();
        let got = find_user_read_articles_by_board_article_ids(&user_id, &ids).await;
        assert_eq!(got.unwrap().len(), 1);

        let like_guest = UUserID::from("Guest");
        set_user_read_article(
            &content,
            &like_guest,
            &board_id,
            &article_id,
            update_nano_ts,
        )
        .await;
        assert_eq!(read_articles(&like_guest, "10_WhoAmI").await.len(), 1);

        // Without a content there is nothing to read.
        let other = UUserID::from("testuser1");
        let nil = Slice::default();
        set_user_read_article(&nil, &other, &board_id, &article_id, update_nano_ts).await;
        assert!(read_articles(&other, "10_WhoAmI").await.is_empty());
    });
}

#[test]
fn test_deserialize_articles_and_update_db_user_read_article() {
    let _t = go_test!("Test_deserializeArticlesAndUpdateDB_userReadArticle");
    let _state = setup_test();
    block_on(async {
        let board_id = BBoardID::from("10_WhoAmI");
        let article_id = ArticleID::from(ARTICLE_ID);
        let list = [Some(ArticleSummary {
            bboard_id: board_id.clone(),
            article_id: article_id.clone(),
            create_time: Time4(1608388506),
            mtime: Time4(1608388508),
            owner: "SYSOP".into(),
            full_title: "[測試] test title".as_bytes().into(),
            real_title: "test title".as_bytes().into(),
            class: "測試".as_bytes().into(),
            idx: "1608388506@1VtW-QXT".into(),
            read: true,
            ..Default::default()
        })];
        let deserialize = async |user_id: &UUserID| {
            let update_nano_ts = now_nano_ts();
            deserialize_user_articles_and_update_db(
                user_id,
                &board_id,
                &list,
                update_nano_ts,
                false,
            )
            .await
            .unwrap()
        };

        let (_, read_map) = deserialize(&guest_id()).await;
        assert!(read_map[&article_id]);
        assert!(read_articles(&guest_id(), "10_WhoAmI").await.is_empty());
        assert!(read_articles(&guest_id(), "").await.is_empty());

        // Only the exact id is that of the guest.
        for user_id in ["testuser0", "Guest"].map(UUserID::from) {
            deserialize(&user_id).await;
            let got = read_articles(&user_id, "10_WhoAmI").await;
            assert_eq!(got.len(), 1);
            assert_eq!(got[0].board_id, board_id);
        }
    });
}
