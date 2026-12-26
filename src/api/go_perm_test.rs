//! Compares the decisions about permissions with those that `tools/export-fixtures api` has
//! recorded.

use super::testinit::setup_test;
use super::*;
use crate::gocompat::error::Result;
use crate::gocompat::{GoValue, Slice};
use crate::pttbbs::bbs::{ArticleID, BBoardID, UUserID};
use crate::schema::{
    ARTICLE_C, ArticlePermInfo, BOARD_C, BoardPermInfo, USER_BOARD_C, USER_C, UserBoard,
    UserPermInfo, get_user_perm_info,
};
use crate::testutil::block_on;
use crate::testutil::fixture::bson_var;
use crate::types::now_nano_ts;
use crate::{bson_m, go_struct};

go_struct! {
    /// Every time is an offset from now.
    #[derive(Debug, Clone, PartialEq)]
    pub struct PermCase {
        pub user_id: UUserID => UserID bson:"user_id";
        pub board_id: BBoardID => BoardID bson:"board_id";
        pub user: UserPermInfo => User bson:"user";
        pub board: BoardPermInfo => Board bson:"board";
        pub user_board: Option<UserBoard> => UserBoard bson:"user_board";
        pub readable: isize => Readable bson:"readable";
        pub article: ArticlePermInfo => Article bson:"article";
        pub expected: Slice<String> => Expected bson:"expected";
        pub posttime: isize => Posttime bson:"posttime";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct PermCall {
        pub user_id: UUserID => UserID bson:"user_id";
        pub is_over18: bool => IsOver18 bson:"over18";
        pub board_id: BBoardID => BoardID bson:"board_id";
        pub expected: Slice<String> => Expected bson:"expected";
    }
}

fn fixture<T: GoValue + Default>(name: &str) -> T {
    bson_var("api/perms.bson", name)
}

fn now() -> i64 {
    // The texts have seconds, which must not change until the check.
    now_nano_ts().0 + 900_000_000
}

fn text(result: Result<()>) -> String {
    result.map_or_else(|e| e.to_string(), |()| "ok".to_string())
}

fn readable(bits: isize) -> UserBoardPermReadable {
    UserBoardPermReadable {
        is_sysop: bits & 1 != 0,
        is_police: bits & 2 != 0,
        is_bm: bits & 4 != 0,
        is_board_friend: bits & 8 != 0,
    }
}

fn readable_text(readable: Result<UserBoardPermReadable>) -> String {
    let readable = match readable {
        Ok(readable) => readable,
        Err(e) => return e.to_string(),
    };
    let reasons = [
        (readable.is_sysop, " sysop"),
        (readable.is_police, " police"),
        (readable.is_bm, " bm"),
        (readable.is_board_friend, " friend"),
    ];
    let reasons = reasons.iter().filter(|(is_set, _)| *is_set);
    let reasons: String = reasons.map(|(_, name)| *name).collect();
    format!("ok{reasons}")
}

fn map_text(article_perm_map: Result<ArticlePermMap>) -> String {
    let article_perm_map = match article_perm_map {
        Ok(article_perm_map) => article_perm_map,
        Err(e) => return e.to_string(),
    };
    let texts = article_perm_map.into_iter();
    let texts = texts.map(|(article_id, each)| format!("{article_id}={}", text(each)));
    format!("ok {}", texts.collect::<Vec<_>>().join(", "))
}

async fn store_boards() {
    for board in &fixture::<Slice<BoardPermInfo>>("boards") {
        let query = bson_m! { "bid" => board.bboard_id };
        BOARD_C.get().update(&query, board).await.unwrap();
    }
}

/// Two users cannot have the same username, so everyone needs one.
async fn store_posttime(user_id: &UUserID, posttime: isize) {
    let query = bson_m! { "user_id" => *user_id };
    let user = bson_m! {
        "user_id" => *user_id,
        "username" => *user_id,
        "postitme" => posttime,
    };
    USER_C.get().update(&query, &user).await.unwrap();
}

async fn results(case: &PermCase) -> Vec<String> {
    let now = now();
    let mut user = case.user.clone();
    user.cooldown_nano_ts.0 += now;
    let mut user_board = case.user_board.clone();
    if let Some(user_board) = &mut user_board {
        user_board.board_bucket_expire_nano_ts.0 += now;
    }
    let user_board = user_board.as_ref();
    let (user_id, board, article) = (&case.user_id, &case.board, &case.article);
    let given = readable(case.readable);
    let readable = check_user_board_perm_readable_core(user_id, &user, board, user_board).await;
    let deletable = check_user_article_perm_deletable_core(user_id, article, &given);
    let mut results = vec![
        text(check_user_board_perm_creatable_core(&user)),
        readable_text(readable),
        text(check_user_article_perm_editable_core(user_id, article)),
        text(deletable),
    ];
    if user_board.is_some() {
        let board_id = &case.board_id;
        let postable = check_user_board_perm_postable_core(
            user_id, board_id, &user, board, user_board, &given,
        );
        results.push(text(postable.await));
    }
    results
}

#[test]
fn random_users_may_do_on_random_boards_what_go_allows() {
    let _state = setup_test();
    let cases: Slice<PermCase> = fixture("cases");
    assert!(cases.len() >= 1000);
    block_on(async {
        store_boards().await;
        for case in &cases {
            store_posttime(&case.user_id, 7).await;
            assert_eq!(results(case).await, case.expected[..], "{case:?}");
            let stored = get_user_perm_info(&case.user_id).await.unwrap().unwrap();
            assert_eq!(stored.posttime, case.posttime, "{case:?}");
        }
    });
}

async fn call_results(user: &UserInfo, board_id: &BBoardID) -> Vec<String> {
    let article_ids = ["missing", "by adult", "by bm", "deleted", "by guest"];
    let article_ids: Vec<ArticleID> = article_ids.into_iter().map(ArticleID::from).collect();
    let missing = vec![article_ids[0].clone()].into();
    let none = Slice::default();
    let mut results = vec![
        text(check_user_board_perm_creatable(user).await),
        readable_text(check_user_board_perm_readable(user, board_id).await),
        text(check_user_board_perm_postable(user, board_id).await),
        text(check_user_board_perm_editable(user, board_id).await),
        map_text(check_user_articles_perm_editable(user, board_id, &none, None).await),
        map_text(check_user_articles_perm_deletable(user, board_id, &missing, None).await),
    ];
    for article_id in &article_ids {
        results.extend([
            text(check_user_article_perm_readable(user, board_id, article_id, true).await),
            text(check_user_article_perm_readable(user, board_id, article_id, false).await),
            text(check_user_article_perm_editable(user, board_id, article_id, true).await),
            text(check_user_article_perm_editable(user, board_id, article_id, false).await),
            text(check_user_article_perm_deletable(user, board_id, article_id).await),
        ]);
    }
    let article_ids = article_ids.into();
    for readable in [None, Some(readable(0)), Some(readable(4))] {
        let readable = readable.as_ref();
        let both =
            check_user_articles_perm_editable_deletable(user, board_id, &article_ids, readable);
        let (editable, deletable) = match both.await {
            Ok((editable, deletable)) => (Ok(editable), Ok(deletable)),
            Err(e) => (Err(e.clone()), Err(e)),
        };
        results.extend([
            map_text(
                check_user_articles_perm_editable(user, board_id, &article_ids, readable).await,
            ),
            map_text(
                check_user_articles_perm_deletable(user, board_id, &article_ids, readable).await,
            ),
            map_text(editable),
            map_text(deletable),
        ]);
    }
    results
}

#[test]
fn stored_users_may_do_on_stored_boards_what_go_allows() {
    let _state = setup_test();
    let calls: Slice<PermCall> = fixture("calls");
    assert!(calls.len() > 100);
    block_on(async {
        store_boards().await;
        for each in &fixture::<Slice<UserPermInfo>>("users") {
            store_posttime(&each.user_id, 0).await;
            let query = bson_m! { "user_id" => each.user_id };
            USER_C.get().update(&query, each).await.unwrap();
        }
        for each in &fixture::<Slice<UserBoard>>("user_boards") {
            let query = bson_m! { "user_id" => each.user_id, "bid" => each.bboard_id };
            USER_BOARD_C.get().update(&query, each).await.unwrap();
        }
        for each in &fixture::<Slice<ArticlePermInfo>>("articles") {
            let query = bson_m! { "bid" => each.bboard_id, "aid" => each.article_id };
            ARTICLE_C.get().update(&query, each).await.unwrap();
        }
        for call in &calls {
            let user = UserInfo::new(call.user_id.clone(), call.is_over18);
            let got = call_results(&user, &call.board_id).await;
            assert_eq!(got, call.expected[..], "{call:?}");
        }
    });
}
