use super::testinit::{TEST_IP, deserialize_user_detail_and_update_db_for_test, setup_test};
use super::*;
use crate::apitypes::ArticleSummary;
use crate::go_test;
use crate::gocompat::Slice;
use crate::testutil::block_on;
use crate::testutil::fixture::api_var;
use crate::types::{DEFAULT_COLOR, NanoTS, Rune, Time8};

/// Lines of one rune each, in the default colors.
pub(super) fn lines_of(lines: &[&str]) -> Slice<Slice<Option<Rune>>> {
    let line = |utf8: &&str| Slice::from(vec![Some(rune(utf8))]);
    lines.iter().map(line).collect()
}

pub(super) fn rune(utf8: &str) -> Rune {
    Rune {
        utf8: utf8.into(),
        color0: DEFAULT_COLOR,
        color1: DEFAULT_COLOR,
        ..Default::default()
    }
}

/// The user SYSOP, and one of the boards that the mock of go-pttbbs knows.
pub(super) async fn store_sysop_and_board(board: &str) {
    let update_nano_ts = NanoTS(123456890000000000);
    let sysop = api_var("testUserSYSOP_b");
    deserialize_user_detail_and_update_db_for_test(&sysop, update_nano_ts).await;
    let boards = [api_var(board)];
    let user_id = "SYSOP".into();
    let stored = deserialize_user_boards_and_update_db(&user_id, &boards, update_nano_ts);
    stored.await.unwrap();
}

/// The article that most Go tests begin with.
pub(super) async fn create_test_article(
    fboard_id: &str,
    content: Slice<Slice<Option<Rune>>>,
) -> CreateArticleResult {
    let user = UserInfo::new("SYSOP".into(), true);
    let params = CreateArticleParams {
        post_type: "測試".into(),
        title: "this is a test".into(),
        content,
    };
    let path = CreateArticlePath {
        fboard_id: fboard_id.into(),
    };
    let created = create_article(TEST_IP, &user, &params, &path, &Context::default()).await;
    created.unwrap()
}

pub(super) fn two_runes() -> Slice<Slice<Option<Rune>>> {
    vec![vec![Some(rune("測試0")), Some(rune("測試1"))].into()].into()
}

#[test]
fn test_create_article() {
    let t = go_test!("TestCreateArticle");
    let _state = setup_test();
    block_on(store_sysop_and_board("testBoardSummaryWhoAmI_b"));

    t.run_async("", async {
        let got = create_test_article("WhoAmI", two_runes()).await;
        let want = ArticleSummary {
            fboard_id: "WhoAmI".into(),
            article_id: "M.1607937174.A.082".into(),
            is_deleted: false,
            create_time: Time8(1607937174),
            mtime: Time8(1607937100),
            recommend: 0,
            owner: "SYSOP".into(),
            title: "this is a test".into(),
            class: "測試".into(),
            url: "http://localhost:5173/board/WhoAmI/article/M.1607937174.A.082".into(),
            read: false,

            token_user: "SYSOP".into(),
            ..Default::default()
        };
        assert_eq!(got, want);
    });
}
