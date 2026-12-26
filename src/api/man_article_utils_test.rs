use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::mand::Entry;
use crate::pttbbs::bbs::BBoardID;
use crate::schema::{
    get_man_article_content_info, get_man_article_detail_summary, get_man_article_summaries,
    try_lock,
};
use crate::testutil::block_on;
use crate::types::{ManArticleID, NanoTS, Rune};

const UPDATE_NANO_TS: NanoTS = NanoTS(1608386281000000000);

fn board_id() -> BBoardID {
    "10_WhoAmI".into()
}

fn entry(path: &str) -> Entry {
    Entry {
        board_name: "WhoAmI".into(),
        path: path.into(),
        title: "title".into(),
        ..Default::default()
    }
}

#[test]
fn test_deserialize_pb_man_articles_and_update_db() {
    let _t = go_test!("TestDeserializePBManArticlesAndUpdateDB");
    let _state = setup_test();
    block_on(async {
        let level_idx = ManArticleID::from("D1");
        let entries = [entry("D1/M.1.A.1"), entry("D1/M.2.A.2")];
        let deserialize = async |entries: &[Entry]| {
            deserialize_pb_man_articles_and_update_db(
                &board_id(),
                &level_idx,
                entries,
                UPDATE_NANO_TS,
            )
            .await
        };
        let got = deserialize(&entries).await.unwrap();
        let ids: Vec<_> = got
            .iter()
            .map(|each| (&*each.article_id.0, each.idx))
            .collect();
        assert_eq!(ids, [("D1/M.1.A.1", 0), ("D1/M.2.A.2", 1)]);
        let stored = get_man_article_summaries(&board_id(), &level_idx).await;
        assert_eq!(stored.unwrap()[..], got);
    });
}

#[test]
fn test_update_man_article_content_info() {
    let _t = go_test!("TestUpdateManArticleContentInfo");
    let _state = setup_test();
    block_on(async {
        let article_id = ManArticleID::from("M.1.A.1");
        let entries = [entry("M.1.A.1")];
        let level_idx = "".into();
        deserialize_pb_man_articles_and_update_db(
            &board_id(),
            &level_idx,
            &entries,
            UPDATE_NANO_TS,
        )
        .await
        .unwrap();
        let line = vec![Some(Rune {
            utf8: "text".into(),
            ..Default::default()
        })];
        let content = vec![line.into()].into();
        for (md5, want) in [("", ""), ("an md5", "an md5")] {
            update_man_article_content_info(
                &board_id(),
                &article_id,
                &content,
                md5,
                UPDATE_NANO_TS,
            )
            .await
            .unwrap();
            let stored = get_man_article_content_info(&board_id(), &article_id, true).await;
            let stored = stored.unwrap().unwrap();
            assert_eq!(stored.content_md5, want);
            assert_eq!(stored.content.len(), want.len().min(1));
        }
    });
}

#[test]
fn test_try_get_man_article_content_info() {
    let _t = go_test!("TestTryGetManArticleContentInfo");
    let _state = setup_test();
    block_on(async {
        let get = async |path: &str| {
            try_get_man_article_content_info(
                &"SYSOP".into(),
                &board_id(),
                &path.into(),
                &Context::default(),
                false,
                true,
            )
            .await
        };
        let path = "M.1608386280.A.BC9";
        assert_eq!(get(path).await, Err(ERR_NO_ARTICLE));

        let entries = [entry(path), entry("M.1.A.1")];
        let level_idx = "".into();
        deserialize_pb_man_articles_and_update_db(
            &board_id(),
            &level_idx,
            &entries,
            UPDATE_NANO_TS,
        )
        .await
        .unwrap();
        // The mock of mand has no content for this one.
        assert_eq!(get("M.1.A.1").await, Err(ERR_NO_ARTICLE));

        let lock_key = man_article_lock_key(&board_id(), &path.into());
        let lock_token = try_lock(&lock_key, ARTICLE_LOCK_TS_DURATION).await.unwrap();
        get(path).await.unwrap_err();
        crate::schema::unlock(&lock_key, &lock_token).await.unwrap();

        let fetched = get(path).await.unwrap();
        assert!(!fetched.content.is_empty());
        assert_ne!(fetched.content_md5, "");
        let stored = get_man_article_detail_summary(&board_id(), &path.into()).await;
        let stored = stored.unwrap().unwrap();
        assert_eq!(stored.content_md5, fetched.content_md5);
        assert_eq!(stored.content_mtime, stored.mtime);

        // The article has not changed, so this one does not need the lock.
        try_lock(&lock_key, ARTICLE_LOCK_TS_DURATION).await.unwrap();
        let again = get(path).await.unwrap();
        assert_eq!(again.content_md5, fetched.content_md5);
        assert_eq!(again.content.len(), fetched.content.len());
    });
}
