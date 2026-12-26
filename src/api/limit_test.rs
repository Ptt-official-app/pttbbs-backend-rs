use super::articles_testinit::{REMOTE_ADDR, minor};
use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::testutil::block_on;

#[test]
fn test_is_valid_limit() {
    let _t = go_test!("Test_isValidLimit");
    for (limit, want) in [
        (-1 << 62, false),
        (-1, false),
        (0, false),
        (1, true),
        (DEFAULT_MAX_LIST, true),
        (MAX_LIMIT, true),
        (MAX_LIMIT + 1, false),
        (1 << 62, false),
    ] {
        assert_eq!(is_valid_limit(limit), want, "{limit}");
    }
}

/// Every list handler must reject an out-of-range limit with 400 before touching the database or the
/// backend.
#[test]
fn test_list_handlers_invalid_limit() {
    let _t = go_test!("TestListHandlersInvalidLimit");
    let _state = setup_test();
    let (user, c) = (minor("SYSOP"), Context::default());

    /// The params and the path of a handler with a limit, and Go's zero values for the rest.
    macro_rules! assert_refused {
        ($handler:ident, $params:ident { $($set:tt)* } $(, $path:expr)?) => {
            for max in [-1, 0, MAX_LIMIT + 1, 1 << 62] {
                let params = $params { max, $($set)* ..zero() };
                let got = $handler(REMOTE_ADDR, &user, &params, $(&$path,)? &c).await;
                let want = Failure::new(400, ERR_INVALID_LIMIT);
                assert_eq!(got.err(), Some(want), "{} {max}", stringify!($handler));
            }
        };
    }
    block_on(async {
        assert_refused!(get_article_blocks, GetArticleBlocksParams {}, zero());
        assert_refused!(get_man_article_blocks, GetManArticleBlocksParams {}, zero());
        assert_refused!(load_article_comments, LoadArticleCommentsParams {}, zero());
        assert_refused!(load_auto_complete_boards, LoadAutoCompleteBoardsParams {});
        assert_refused!(load_class_boards, LoadClassBoardsParams {}, zero());
        let path = LoadFavoriteBoardsPath {
            user_id: "SYSOP".into(),
        };
        assert_refused!(load_favorite_boards, LoadFavoriteBoardsParams {}, path);
        assert_refused!(load_general_articles, LoadGeneralArticlesParams {}, zero());
        assert_refused!(
            load_general_articles,
            LoadGeneralArticlesParams {
                keyword: "a".into(),
            },
            zero()
        );
        assert_refused!(load_general_boards, LoadGeneralBoardsParams {});
        let path = LoadUserArticlesPath {
            user_id: "SYSOP".into(),
        };
        assert_refused!(load_user_articles, LoadUserArticlesParams {}, path);
        let path = LoadUserCommentsPath {
            user_id: "SYSOP".into(),
        };
        assert_refused!(load_user_comments, LoadUserCommentsParams {}, path);
    });
}

fn zero<T: Default>() -> T {
    T::default()
}
