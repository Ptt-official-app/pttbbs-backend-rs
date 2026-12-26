//! The stored boards and articles that the tests of the article handlers start with.

use std::ops::RangeBounds;

use super::testinit::deserialize_user_detail_and_update_db_for_test;
use super::*;
use crate::apitypes::ArticleSummary;
use crate::boardd::{self, BoardRef, board_ref::Ref};
use crate::gocompat::{Slice, json};
use crate::mand;
use crate::pttbbs::bbs::{BBoardID, BoardSummary, UUserID};
use crate::pttbbs::ptttype::BRD_OVER18;
use crate::schema::{ARTICLE_C, USER_ARTICLE_C, UserArticle};
use crate::testutil::fixture::api_var;
use crate::types::{NanoTS, Rune, Time8, now_nano_ts, to_board_article_id};
use crate::{bson_m, schema};

pub type Content = Slice<Slice<Option<Rune>>>;

pub const WHO_AM_I: &str = "10_WhoAmI";
pub const REMOTE_ADDR: &str = "localhost";

pub fn login_user(user_id: &str) -> UserInfo {
    UserInfo::new(user_id.into(), true)
}

/// A user without the cookie that says they are over 18.
pub fn minor(user_id: &str) -> UserInfo {
    UserInfo::new(user_id.into(), false)
}

pub fn content_var(name: &str) -> Content {
    api_var(name)
}

pub fn lines_in(content: &Content, range: impl RangeBounds<usize>) -> Content {
    let range = (range.start_bound().cloned(), range.end_bound().cloned());
    content[range].to_vec().into()
}

/// What a client gets: some fields of a rune are not in JSON.
pub fn content_as_json(content: &Content) -> Content {
    let text = json::to_vec(content).unwrap();
    let mut decoded = Content::default();
    json::from_slice(&text, &mut decoded).unwrap();
    decoded
}

pub async fn store_users() {
    for (name, update_nano_ts) in [
        ("testUserSYSOP_b", 123456890000000000),
        ("testUserChhsiao123_b", 123456891000000000),
    ] {
        let user = api_var(name);
        deserialize_user_detail_and_update_db_for_test(&user, NanoTS(update_nano_ts)).await;
    }
}

async fn store_boards(boards: &[Option<BoardSummary>]) {
    let update_nano_ts = NanoTS(123456890000000000);
    deserialize_user_boards_and_update_db(&"SYSOP".into(), boards, update_nano_ts)
        .await
        .unwrap();
}

/// The boards `10_WhoAmI` and `1_SYSOP`, with the users.
pub async fn store_users_and_boards() {
    store_users().await;
    let boards = ["testBoardSummaryWhoAmI_b", "testBoardSummarySYSOP_b"];
    store_boards(&boards.map(api_var)).await;
}

/// `setupOver18AndNormalBoards`: only `10_WhoAmI` is for adults.
pub async fn store_over18_and_normal_boards() {
    store_users().await;
    let who_am_i: Option<BoardSummary> = api_var("testBoardSummaryWhoAmI_b");
    let over18 = BoardSummary {
        brd_attr: BRD_OVER18,
        ..who_am_i.unwrap()
    };
    store_boards(&[Some(over18), api_var("testBoardSummarySYSOP_b")]).await;
}

/// `testArticleSummary1_b` and `testArticleSummary2_b`
pub async fn store_two_articles() {
    let articles = ["testArticleSummary1_b", "testArticleSummary2_b"].map(api_var);
    let (user_id, board_id) = ("SYSOP".into(), WHO_AM_I.into());
    let update_nano_ts = NanoTS(123456892000000000);
    deserialize_user_articles_and_update_db(&user_id, &board_id, &articles, update_nano_ts, false)
        .await
        .unwrap();
}

/// The posts that the mock of boardd has on a board.
pub async fn store_posts(brdname: &str, board_id: &str, is_bottom: bool) {
    let request = boardd::ListRequest {
        r#ref: Some(BoardRef {
            r#ref: Some(Ref::Name(brdname.into())),
        }),
        include_posts: !is_bottom,
        include_bottoms: is_bottom,
        length: 101,
        ..Default::default()
    };
    let reply = boardd::cli().list(request, None).await.unwrap();
    let board_id = BBoardID::from(board_id);
    deserialize_pb_articles_and_update_db(&board_id, &reply.posts, now_nano_ts(), is_bottom)
        .await
        .unwrap();
}

/// The digest that the mock of mand has.
pub async fn store_man_articles() {
    let request = mand::ListRequest {
        board_name: "WhoAmI".into(),
        path: String::new(),
    };
    let entries = mand::cli().list(request, None).await.unwrap().entries;
    let (board_id, level_idx) = (WHO_AM_I.into(), "".into());
    deserialize_pb_man_articles_and_update_db(&board_id, &level_idx, &entries, now_nano_ts())
        .await
        .unwrap();
}

/// `markTestArticleDeleted`
pub async fn mark_article_deleted(board_id: &str, article_id: &str) {
    let query = bson_m! { "bid" => board_id.to_string(), "aid" => article_id.to_string() };
    let is_deleted = bson_m! { "deleted" => true };
    let article_c = ARTICLE_C.get();
    article_c
        .update_one_only(&query, &is_deleted)
        .await
        .unwrap();
}

pub async fn mark_read(user_id: &str, board_id: &str, article_id: &str, read_at: Time8) {
    let read = UserArticle {
        user_id: UUserID::from(user_id),
        board_id: board_id.into(),
        article_id: article_id.into(),
        board_article_id: to_board_article_id(&board_id.into(), &article_id.into()),
        read_update_nano_ts: read_at.to_nano_ts(),
        ..Default::default()
    };
    USER_ARTICLE_C.get().update(&read, &read).await.unwrap();
}

/// The time of reading that is stored for an article.
pub async fn read_at(user_id: &str, board_id: &str, article_id: &str) -> Option<NanoTS> {
    let query = bson_m! {
        "user_id" => user_id.to_string(),
        "bid" => board_id.to_string(),
        "aid" => article_id.to_string(),
    };
    let found: Slice<UserArticle> = USER_ARTICLE_C
        .get()
        .find(&query, 0, None, None)
        .await
        .unwrap();
    found.first().map(|each| each.read_update_nano_ts)
}

/// The digest entry of the article with testUtf8Content3Utf8, which keeps the signature.
pub fn man_content() -> Content {
    let content = content_var("testUtf8Content3Utf8").into_vec();
    let signature = content_var("testUtf8Signature3Utf8").into_vec();
    content.into_iter().chain(signature).collect()
}

/// An article of the mock of boardd on the board `WhoAmI`. The create time is in the id.
pub fn summary(
    article_id: &str,
    idx: &str,
    mtime: i64,
    recommend: isize,
    owner: &str,
    title: &str,
    class: &str,
) -> ArticleSummary {
    let create_time = article_id.split('.').nth(1).unwrap().parse().unwrap();
    ArticleSummary {
        fboard_id: "WhoAmI".into(),
        article_id: article_id.into(),
        create_time: Time8(create_time),
        mtime: Time8(mtime),
        recommend,
        owner: owner.into(),
        title: title.into(),
        class: class.into(),
        url: format!("http://localhost:5173/board/WhoAmI/article/{article_id}"),
        idx: idx.into(),
        ..Default::default()
    }
}

pub fn this_is_sysop() -> ArticleSummary {
    let (id, idx) = ("M.1234560000.A.081", "1234560000@19bUG021");
    summary(id, idx, 1234560000, 13, "SYSOP", "這是 SYSOP", "問題")
}

pub fn and_then() -> ArticleSummary {
    let (id, idx) = ("M.1234567890.A.123", "1234567890@19bWBI4Z");
    summary(id, idx, 1234567889, 8, "okcool", "然後呢？～", "問題")
}

pub fn new_book() -> ArticleSummary {
    let (id, idx) = ("M.1607937174.A.081", "1607937174@1VrooM21");
    summary(id, idx, 1607937100, 3, "teemo", "新書的情報", "閒聊")
}

/// One article for adults and one for everybody.
pub async fn store_articles_of_teemo() {
    let articles = [
        (WHO_AM_I, "1VrooM21", 1607937174000000000),
        ("1_SYSOP", "19bWBI4Z", 1607937175000000000),
    ];
    let articles = articles.map(
        |(board_id, article_id, create_time)| schema::ArticleSummary {
            bboard_id: board_id.into(),
            article_id: article_id.into(),
            board_article_id: to_board_article_id(&board_id.into(), &article_id.into()),
            owner: "teemo".into(),
            create_time: NanoTS(create_time),
            ..Default::default()
        },
    );
    schema::update_article_summaries(&articles, NanoTS(1234567890000000000))
        .await
        .unwrap();
}
