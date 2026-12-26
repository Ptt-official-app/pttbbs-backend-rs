use super::articles_testinit::*;
use super::testinit::setup_test;
use super::*;
use crate::schema::USER_ARTICLE_C;
use crate::testutil::block_on;
use crate::types::Time8;
use crate::{bson_m, go_test};

fn path(farticle_id: &str) -> GetArticleBlocksPath {
    GetArticleBlocksPath {
        fboard_id: "WhoAmI".into(),
        farticle_id: farticle_id.into(),
    }
}

async fn blocks(
    params: &GetArticleBlocksParams,
    article_id: &str,
) -> ApiResult<GetArticleBlocksResult> {
    let (user, c) = (login_user("SYSOP"), Context::default());
    get_article_blocks(REMOTE_ADDR, &user, params, &path(article_id), &c).await
}

#[test]
fn test_get_article_blocks() {
    let t = go_test!("TestGetArticleBlocks");
    let _state = setup_test();
    block_on(async {
        store_users_and_boards().await;
        store_posts("WhoAmI", WHO_AM_I, false).await;
    });
    let content3 = content_var("testContent3Utf8");
    let content11 = content_var("testContent11Utf8");
    let first = GetArticleBlocksResult {
        content: lines_in(&content3, 4..),
        owner: "SYSOP".into(),
        create_time: Time8(1608386280),
        mtime: Time8(1608386280),
        title: "測試一下特殊字～".into(),
        recommend: 9,
        class: "心得".into(),
        ip: "172.22.0.1".into(),
        bbs: "批踢踢 docker(pttdocker.test)".into(),
        token_user: "SYSOP".into(),
        ..Default::default()
    };
    let second = GetArticleBlocksResult {
        content: lines_in(&content11, 4..54),
        owner: "cheinshin".into(),
        create_time: Time8(1607202240),
        mtime: Time8(1607202240),
        title: "TVBS六都民調 侯奪冠、盧升第四、柯墊底".into(),
        recommend: 23,
        class: "新聞".into(),
        ip: "49.216.65.39".into(),
        host: "臺灣".into(),
        bbs: "批踢踢實業坊(ptt.cc)".into(),
        token_user: "SYSOP".into(),
        ..Default::default()
    };
    for (article_id, want, has_next) in [
        ("M.1608386280.A.BC9", first, false),
        ("M.1607202240.A.30D", second, true),
    ] {
        t.run_async("", async {
            let mut got = blocks(&GetArticleBlocksParams::new(), article_id)
                .await
                .unwrap();
            // The id of the content is a new one each time.
            let next_idx = std::mem::take(&mut got.next_idx);
            assert_eq!(next_idx.ends_with("^1"), has_next, "{next_idx}");
            assert_eq!(got, want);
        });
    }
}

#[test]
fn the_pages_of_an_article_are_the_whole_article() {
    let _state = setup_test();
    block_on(async {
        store_users_and_boards().await;
        store_posts("WhoAmI", WHO_AM_I, false).await;
        let content = content_var("testContent11Utf8");
        let mut params = GetArticleBlocksParams::new();
        let mut got = Vec::new();
        for _ in 0..content.len() {
            let page = blocks(&params, "M.1607202240.A.30D").await.unwrap();
            // Only the first page tells about the article.
            assert_eq!(page.title.is_empty(), !params.start_idx.is_empty());
            got.extend(page.content.iter().cloned());
            if page.next_idx.is_empty() {
                break;
            }
            params.start_idx = page.next_idx;
        }
        assert_eq!(got[..], content[4..]);
    });
}

#[test]
fn only_the_first_page_marks_the_article_as_read() {
    let _state = setup_test();
    block_on(async {
        store_users_and_boards().await;
        store_posts("WhoAmI", WHO_AM_I, false).await;
        let is_read = async || read_at("SYSOP", WHO_AM_I, "1Vo_N0CD").await;
        assert!(is_read().await.is_none());
        let params = GetArticleBlocksParams::new();
        let next_idx = blocks(&params, "M.1607202240.A.30D")
            .await
            .unwrap()
            .next_idx;
        assert!(is_read().await.is_some());

        let of_user = bson_m! { "user_id" => "SYSOP".to_string() };
        USER_ARTICLE_C.get().remove(&of_user).await.unwrap();
        let params = GetArticleBlocksParams {
            start_idx: next_idx,
            ..params
        };
        blocks(&params, "M.1607202240.A.30D").await.unwrap();
        assert!(is_read().await.is_none());
    });
}
