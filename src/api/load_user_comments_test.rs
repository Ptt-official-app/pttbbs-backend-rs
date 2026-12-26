use std::time::Duration;

use tokio::time::timeout;

use super::articles_testinit::*;
use super::testinit::setup_test;
use super::*;
use crate::apitypes::{ARTICLE_COMMENT_TYPE_COMMENT, ArticleComment};
use crate::go_test;
use crate::pttbbs::bbs::ArticleID;
use crate::pttbbs::ptttype::{COMMENT_TYPE_BOO, COMMENT_TYPE_RECOMMEND, CommentType};
use crate::schema::{ArticleSummary, Comment, update_article_summaries, update_comments};
use crate::testutil::block_on;
use crate::types::{
    DEFAULT_COLOR, NanoTS, READ_STATUS_COMMENT_TIME, READ_STATUS_CREATE_TIME, READ_STATUS_MTIME,
    READ_STATUS_UNREAD, Rune, Time8, to_board_article_id,
};

const TIME_LIMIT: Duration = Duration::from_secs(5);

async fn load(user: &UserInfo, owner_id: &str) -> ApiResult<LoadUserCommentsResult> {
    let path = LoadUserCommentsPath {
        user_id: owner_id.into(),
    };
    let params = LoadUserCommentsParams::new();
    load_user_comments(REMOTE_ADDR, user, &params, &path, &Context::default()).await
}

#[test]
fn test_load_user_comments() {
    let t = go_test!("TestLoadUserComments");
    let _state = setup_test();
    block_on(async {
        store_users_and_boards().await;
        store_two_articles().await;
        mark_read("SYSOP", WHO_AM_I, "19bWBI4Z", Time8(1608388624)).await;
        mark_read("SYSOP", WHO_AM_I, "1VrooM21", Time8(1608388624)).await;
        let path = GetArticleDetailPath {
            fboard_id: "WhoAmI".into(),
            farticle_id: "M.1607937174.A.081".into(),
        };
        let (user, params) = (login_user("SYSOP"), GetArticleDetailParams {});
        get_article_detail(REMOTE_ADDR, &user, &params, &path, &Context::default())
            .await
            .unwrap();
    });
    let comment = |cid: &str, comment_type: CommentType, time: i64, utf8: &str, dbcs: Vec<u8>| {
        let rune = Rune {
            utf8: utf8.into(),
            color0: DEFAULT_COLOR,
            color1: DEFAULT_COLOR,
            big5: dbcs.clone().into(),
            dbcs: dbcs.into(),
            ..Default::default()
        };
        Some(ArticleComment {
            fboard_id: "WhoAmI".into(),
            farticle_id: "M.1607937174.A.081".into(),
            create_time: Time8(1607937174),
            mtime: Time8(1607937100),
            recommend: 3,
            n_comments: 3,
            owner: "teemo".into(),
            title: "再來呢？～".into(),
            money: 12,
            class: "問題".into(),
            url: "http://localhost:5173/board/WhoAmI/article/M.1607937174.A.081".into(),
            read: READ_STATUS_MTIME,
            idx: format!("c#{time}000000000@{cid}"),
            the_type: ARTICLE_COMMENT_TYPE_COMMENT.into(),
            comment_id: cid.into(),
            comment_type,
            comment_create_time: Time8(time),
            comment: vec![vec![Some(rune)].into()].into(),
            ..Default::default()
        })
    };
    let list = vec![
        comment(
            "FlIk7pJMoAA:cLGi8fC4fapuiBkTXHU2OA",
            COMMENT_TYPE_BOO,
            1608388624,
            "噓～",
            [&b"\xbcN\xa1\xe3"[..], &[b' '; 48]].concat(),
        ),
        comment(
            "FlIk36uaIAA:FQaNH8WkdAbEGD7yp2Zkvg",
            COMMENT_TYPE_RECOMMEND,
            1608388560,
            "推",
            [&b"\xb1\xc0"[..], &[b' '; 50]].concat(),
        ),
    ];
    let want = LoadUserCommentsResult {
        list: list.into(),
        next_idx: String::new(),
        token_user: "SYSOP".into(),
    };
    t.run_async("", async {
        let got = load(&login_user("SYSOP"), "chhsiao123").await;
        assert_eq!(got, Ok(want));
    });
}

#[test]
fn test_load_user_comments_restricted_board() {
    let _t = go_test!("TestLoadUserComments_restrictedBoard");
    let _state = setup_test();
    block_on(async {
        store_over18_and_normal_boards().await;
        store_articles_of_teemo().await;
        let comments = [
            (WHO_AM_I, "1VrooM21", "c1", 1607937176000000000),
            ("1_SYSOP", "19bWBI4Z", "c2", 1607937177000000000),
        ];
        let comments = comments.map(|(board_id, article_id, comment_id, sort_time)| Comment {
            bboard_id: board_id.into(),
            article_id: article_id.into(),
            comment_id: comment_id.into(),
            the_type: COMMENT_TYPE_RECOMMEND,
            owner: "teemo".into(),
            sort_time: NanoTS(sort_time),
            ..Default::default()
        });
        update_comments(&comments, NanoTS(1234567890000000000))
            .await
            .unwrap();

        // no over-18 cookie: the comment in the over-18 board must be filtered out.
        let got = load(&minor("chhsiao123"), "teemo").await.unwrap();
        let boards = got
            .list
            .iter()
            .flatten()
            .map(|each| each.fboard_id.to_string());
        assert_eq!(boards.collect::<Vec<_>>(), ["SYSOP"]);

        // SYSOP can read both.
        let got = load(&login_user("SYSOP"), "teemo").await.unwrap();
        assert_eq!(got.list.len(), 2);
    });
}

const SAME_TIME: i64 = 1607937176000000000;

/// Comments at [`SAME_TIME`] on the board for adults, except for the one with `readable_idx`, and
/// then `later` readable ones, a nanosecond apart from each other.
async fn store_comments_of_one_time(
    number: i64,
    readable_idx: Option<i64>,
    later: i64,
    is_descending: bool,
) {
    store_over18_and_normal_boards().await;
    store_articles_of_teemo().await;
    let comment = |idx: i64, is_readable: bool, sort_time: i64| {
        let (board_id, article_id) = match is_readable {
            true => ("1_SYSOP", "19bWBI4Z"),
            false => (WHO_AM_I, "1VrooM21"),
        };
        Comment {
            bboard_id: board_id.into(),
            article_id: article_id.into(),
            comment_id: format!("c{idx}").as_str().into(),
            the_type: COMMENT_TYPE_RECOMMEND,
            owner: "teemo".into(),
            sort_time: NanoTS(sort_time),
            ..Default::default()
        }
    };
    let direction = if is_descending { -1 } else { 1 };
    let same_time = (0..number).map(|idx| comment(idx, readable_idx == Some(idx), SAME_TIME));
    let later = (1..=later).map(|idx| comment(number + idx - 1, true, SAME_TIME + direction * idx));
    let comments: Vec<_> = same_time.chain(later).collect();
    update_comments(&comments, NanoTS(1234567890000000000))
        .await
        .unwrap();
}

/// The ids of the comments, and the next index.
async fn load_as_minor(limit: isize, is_descending: bool) -> (Vec<String>, String) {
    let path = LoadUserCommentsPath {
        user_id: "teemo".into(),
    };
    let params = LoadUserCommentsParams {
        start_idx: String::new(),
        descending: is_descending,
        max: limit,
    };
    let (user, c) = (minor("chhsiao123"), Context::default());
    let got = load_user_comments(REMOTE_ADDR, &user, &params, &path, &c);
    let got = timeout(TIME_LIMIT, got).await;
    let got = got.expect("the comments take too long").unwrap();
    let ids = got.list.iter().flatten();
    let ids = ids.map(|each| each.comment_id.to_string());
    (ids.collect(), got.next_idx)
}

#[test]
fn comments_after_many_unreadable_ones_of_the_same_time_are_found() {
    for is_descending in [true, false] {
        let second = match is_descending {
            true => "c#1607937175999999998@c6",
            false => "c#1607937176000000002@c6",
        };
        // The last round keeps the index of the round before, which is one of the same time.
        let same_time = "c#1607937176000000000@c";
        for (later, ids, next_idx) in [
            (0, vec![], same_time),
            (1, vec!["c5"], same_time),
            (2, vec!["c5"], second),
        ] {
            let _state = setup_test();
            block_on(async {
                store_comments_of_one_time(5, None, later, is_descending).await;
                let got = load_as_minor(1, is_descending).await;
                assert_eq!(got.0, ids, "{is_descending} {later}");
                assert!(
                    got.1.starts_with(next_idx),
                    "{is_descending} {later} {}",
                    got.1
                );
            });
        }
    }
}

#[test]
fn a_comment_among_many_of_the_same_time_is_listed_once() {
    let _state = setup_test();
    block_on(async {
        store_comments_of_one_time(20, Some(4), 1, false).await;
        let (ids, _) = load_as_minor(2, false).await;
        assert_eq!(ids, ["c4", "c20"]);
    });
}

#[test]
fn a_comment_is_read_after_the_last_of_its_times() {
    let _state = setup_test();
    block_on(async {
        store_users_and_boards().await;
        const TIME: i64 = 1607937000;
        let time = |seconds: i64| NanoTS((TIME + seconds) * 1_000_000_000);
        // Created at 0, sorted at 10, and the article is changed at 20.
        let cases = [
            (0, READ_STATUS_UNREAD),
            (10, READ_STATUS_CREATE_TIME),
            (11, READ_STATUS_COMMENT_TIME),
            (20, READ_STATUS_COMMENT_TIME),
            (21, READ_STATUS_MTIME),
        ];
        let (mut articles, mut comments) = (Vec::new(), Vec::new());
        for (read_at, _) in cases {
            let article_id = format!("1VrooM{read_at:02}");
            mark_read("SYSOP", WHO_AM_I, &article_id, Time8(TIME + read_at)).await;
            let article_id = ArticleID::from(article_id.as_str());
            articles.push(ArticleSummary {
                bboard_id: WHO_AM_I.into(),
                article_id: article_id.clone(),
                board_article_id: to_board_article_id(&WHO_AM_I.into(), &article_id),
                mtime: time(20),
                ..Default::default()
            });
            comments.push(Comment {
                bboard_id: WHO_AM_I.into(),
                article_id,
                comment_id: format!("c{read_at:02}").as_str().into(),
                the_type: COMMENT_TYPE_RECOMMEND,
                owner: "teemo".into(),
                create_time: time(0),
                sort_time: time(10),
                ..Default::default()
            });
        }
        update_article_summaries(&articles, NanoTS(1))
            .await
            .unwrap();
        update_comments(&comments, NanoTS(1)).await.unwrap();

        let got = load(&login_user("SYSOP"), "teemo").await.unwrap();
        let got = got.list.iter().flatten();
        let mut got: Vec<_> = got
            .map(|each| (each.comment_id.to_string(), each.read))
            .collect();
        got.sort_by(|a, b| a.0.cmp(&b.0));
        let want = cases.map(|(read_at, status)| (format!("c{read_at:02}"), status));
        assert_eq!(got, want);
    });
}
