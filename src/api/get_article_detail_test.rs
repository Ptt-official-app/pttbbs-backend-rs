use std::any::Any;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::http::Method;
use axum::routing::get;

use super::articles_testinit::*;
use super::testinit::{TestRequest, setup_test};
use super::*;
use crate::gocompat::error::Error;
use crate::gocompat::{Bytes, Slice};
use crate::pttbbs::api::GetArticleResult;
use crate::pttbbs::bbs::ArticleID;
use crate::pttbbs::types::Time4;
use crate::schema::{
    ARTICLE_C, ArticleDetailSummary, COMMENT_C, Comment, USER_C, get_article_detail_summary,
};
use crate::testutil::block_on;
use crate::testutil::fixture::api_var;
use crate::types::{DEV, NanoTS, SERVICE_MODE, Time8, now_nano_ts};
use crate::{bson_m, go_test, queue, utils};

fn path(farticle_id: &str) -> GetArticleDetailPath {
    GetArticleDetailPath {
        fboard_id: "WhoAmI".into(),
        farticle_id: farticle_id.into(),
    }
}

async fn detail(user_id: &str, farticle_id: &str) -> ApiResult<GetArticleDetailResult> {
    let (user, c) = (login_user(user_id), Context::default());
    let params = GetArticleDetailParams {};
    get_article_detail(REMOTE_ADDR, &user, &params, &path(farticle_id), &c).await
}

/// Lets the next request fetch the article again.
async fn forget_when_the_content_came(article_id: &ArticleID) {
    let query = bson_m! { "bid" => WHO_AM_I.to_string(), "aid" => article_id.to_string() };
    let long_ago = bson_m! { "content_update_nano_ts" => NanoTS(1) };
    ARTICLE_C
        .get()
        .update_one_only(&query, &long_ago)
        .await
        .unwrap();
}

async fn stored_comments(article_id: &ArticleID) -> Slice<Comment> {
    let query = bson_m! { "bid" => WHO_AM_I.to_string(), "aid" => *article_id };
    let comments: Slice<Comment> = COMMENT_C.get().find(&query, 0, None, None).await.unwrap();
    let is_nil = comments.is_nil();
    let mut comments = comments.into_vec();
    for each in &mut comments {
        each.update_nano_ts = NanoTS(0);
    }
    comments.sort_by_key(|each| each.sort_time);
    match is_nil {
        true => Slice::nil(),
        false => comments.into(),
    }
}

async fn stored_summary(article_id: &ArticleID) -> ArticleDetailSummary {
    let summary = get_article_detail_summary(&WHO_AM_I.into(), article_id).await;
    summary.unwrap().unwrap()
}

#[test]
fn test_get_article_detail() {
    let t = go_test!("TestGetArticleDetail");
    let _state = setup_test();
    block_on(async {
        store_users_and_boards().await;
        store_two_articles().await;
    });
    let content3 = content_var("testContent3Utf8");
    let content4 = content_var("testContent4Utf8");
    let bbs = "批踢踢 docker(pttdocker.test)";

    let bc9 = GetArticleDetailResult {
        bboard_id: "WhoAmI".into(),
        article_id: "M.1608386280.A.BC9".into(),
        owner: "SYSOP".into(),
        nickname: "神".into(),
        create_time: Time8(1608386280),
        mtime: Time8(1608386280),
        url: "http://localhost:5173/board/WhoAmI/article/M.1608386280.A.BC9".into(),
        read: true,
        title: "然後呢？～".into(),
        money: 3,
        recommend: 8,
        class: "問題".into(),
        brdname: "WhoAmI".into(),
        content: lines_in(&content3, 4..),
        content_prefix: lines_in(&content3, ..4),
        ip: "172.22.0.1".into(),
        bbs: bbs.into(),
        token_user: "chhsiao123".into(),
        ..Default::default()
    };
    let summary_bc9 = ArticleDetailSummary {
        bboard_id: WHO_AM_I.into(),
        article_id: "1VtWRel9".into(),
        board_article_id: "10_WhoAmI:1VtWRel9".into(),
        content_md5: "L6QISYJFt-Y5g4Thl-roaw".into(),
        create_time: NanoTS(1608386280000000000),
        mtime: NanoTS(1608386280000000000),
        recommend: 8,
        owner: "SYSOP".into(),
        title: "然後呢？～".into(),
        money: 3,
        class: "問題".into(),
        ip: "172.22.0.1".into(),
        bbs: bbs.into(),
        idx: "1608386280@1VtWRel9".into(),
        ..Default::default()
    };
    let of_081 = GetArticleDetailResult {
        bboard_id: "WhoAmI".into(),
        article_id: "M.1607937174.A.081".into(),
        owner: "teemo".into(),
        create_time: Time8(1607937174),
        mtime: Time8(1607937100),
        url: "http://localhost:5173/board/WhoAmI/article/M.1607937174.A.081".into(),
        read: true,
        title: "再來呢？～".into(),
        money: 12,
        recommend: 3,
        class: "問題".into(),
        brdname: "WhoAmI".into(),
        content: lines_in(&content4, 4..),
        content_prefix: lines_in(&content4, ..4),
        ip: "172.22.0.1".into(),
        bbs: bbs.into(),
        n_comments: 3,
        token_user: "chhsiao123".into(),
        ..Default::default()
    };
    let summary_081 = ArticleDetailSummary {
        bboard_id: WHO_AM_I.into(),
        article_id: "1VrooM21".into(),
        board_article_id: "10_WhoAmI:1VrooM21".into(),
        content_md5: "riiRuKCZzG0gAGpQiq4GJA".into(),
        owner: "teemo".into(),
        first_comments_md5: "3fjMk__1yvzpuEgq8jfdmg".into(),
        create_time: NanoTS(1607937174000000000),
        mtime: NanoTS(1607937100000000000),
        title: "再來呢？～".into(),
        money: 12,
        recommend: 3,
        class: "問題".into(),
        ip: "172.22.0.1".into(),
        bbs: bbs.into(),
        idx: "1607937174@1VrooM21".into(),
        ..Default::default()
    };
    let comments: Slice<Option<Comment>> = api_var("testFullFirstComments4");
    let comments = comments.into_iter().map(Option::unwrap).collect();
    let no_comments = Slice::nil();

    for (name, is_forgotten, want, want_comments, want_summary) in [
        ("0th-BC9", false, &bc9, &no_comments, &summary_bc9),
        ("1st-BC9", false, &bc9, &no_comments, &summary_bc9),
        ("2st-BC9", true, &bc9, &no_comments, &summary_bc9),
        ("0th-081", false, &of_081, &comments, &summary_081),
    ] {
        t.run_async(name, async {
            let article_id = want.article_id.to_article_id();
            if is_forgotten {
                forget_when_the_content_came(&article_id).await;
            }
            let got = detail("chhsiao123", &want.article_id.to_string()).await;
            assert_eq!(got.as_ref(), Ok(want));
            assert_eq!(stored_comments(&article_id).await, *want_comments);
            let got = ArticleDetailSummary {
                content_update_nano_ts: NanoTS(0),
                first_comments_update_nano_ts: NanoTS(0),
                comments_update_nano_ts: NanoTS(0),
                n_comments: 0,
                update_nano_ts: NanoTS(0),
                content_id: Default::default(),
                content_mtime: NanoTS(0),
                ..stored_summary(&article_id).await
            };
            assert_eq!(got, *want_summary);
        });
    }
}

const FETCHED_AT: Time4 = Time4(1608388624);

/// How go-pttbbs answers, and how often it was asked.
struct Upstream {
    _guard: utils::BackendGuard,
    requests: Arc<AtomicUsize>,
}

impl Upstream {
    /// Sends the content of `M.1607937174.A.081`, which has three comments, with another first
    /// line.
    fn sends(first_line: &'static str, mtime: Time4) -> Self {
        let all: Bytes = api_var("testContentAll4");
        let content = [first_line.as_bytes(), b"\n", &all].concat();
        Self::answers(move || {
            Ok(GetArticleResult {
                mtime,
                content: content.clone().into(),
                ..Default::default()
            })
        })
    }

    fn answers(
        answer: impl Fn() -> std::result::Result<GetArticleResult, (isize, Error)>
        + Send
        + Sync
        + 'static,
    ) -> Self {
        let requests = Arc::new(AtomicUsize::new(0));
        let counted = requests.clone();
        let backend = move |_: &str, _: &dyn Any, result: &mut dyn Any| {
            counted.fetch_add(1, Ordering::SeqCst);
            match answer() {
                Ok(article) => {
                    *result.downcast_mut::<Option<GetArticleResult>>().unwrap() = Some(article);
                    (200, Ok(()))
                }
                Err((status_code, e)) => (status_code, Err(e)),
            }
        };
        Upstream {
            _guard: utils::replace_backend(Arc::new(backend)),
            requests,
        }
    }

    fn n_requests(&self) -> usize {
        self.requests.load(Ordering::SeqCst)
    }
}

const FARTICLE_ID: &str = "M.1607937174.A.081";
const ARTICLE_ID: &str = "1VrooM21";

async fn refetch() -> GetArticleDetailResult {
    forget_when_the_content_came(&ARTICLE_ID.into()).await;
    detail("SYSOP", FARTICLE_ID).await.unwrap()
}

#[test]
fn only_newer_content_replaces_the_stored_one() {
    let _state = setup_test();
    block_on(async {
        store_users_and_boards().await;
        store_two_articles().await;
        let first = {
            let _upstream = Upstream::sends("first", FETCHED_AT);
            detail("SYSOP", FARTICLE_ID).await.unwrap()
        };
        let article_id = ARTICLE_ID.into();
        let content_mtime = stored_summary(&article_id).await.content_mtime;
        assert_eq!(content_mtime, NanoTS(1608388624000000000));

        for mtime in [Time4(FETCHED_AT.0 - 1), FETCHED_AT] {
            let upstream = Upstream::sends("second", mtime);
            let again = refetch().await;
            assert_eq!(upstream.n_requests(), 1);
            let shown = (&again.content_prefix, &again.content);
            assert_eq!(shown, (&first.content_prefix, &first.content), "{mtime:?}");
            let summary = stored_summary(&article_id).await;
            assert_eq!(summary.content_mtime, content_mtime);
        }

        let _upstream = Upstream::sends("second", Time4(FETCHED_AT.0 + 1));
        let newer = refetch().await;
        let shown = (&newer.content_prefix, &newer.content);
        assert_ne!(shown, (&first.content_prefix, &first.content));
        let summary = stored_summary(&article_id).await;
        assert_eq!(summary.content_mtime, NanoTS(1608388625000000000));
    });
}

#[test]
fn a_fetched_article_is_read_now_and_a_stored_one_keeps_the_time() {
    let _state = setup_test();
    block_on(async {
        store_users_and_boards().await;
        store_two_articles().await;
        let before = now_nano_ts();
        detail("SYSOP", FARTICLE_ID).await.unwrap();
        let fetched = read_at("SYSOP", WHO_AM_I, ARTICLE_ID).await.unwrap();
        assert!(before <= fetched && fetched <= now_nano_ts());

        detail("SYSOP", FARTICLE_ID).await.unwrap();
        let read_again = read_at("SYSOP", WHO_AM_I, ARTICLE_ID).await;
        assert_eq!(read_again, Some(fetched));

        // Nothing is known about the time of others, or about guests.
        detail("chhsiao123", FARTICLE_ID).await.unwrap();
        let other = read_at("chhsiao123", WHO_AM_I, ARTICLE_ID).await;
        assert_eq!(other, Some(NanoTS(0)));
        detail("guest", FARTICLE_ID).await.unwrap();
        assert_eq!(read_at("guest", WHO_AM_I, ARTICLE_ID).await, None);
    });
}

#[test]
fn the_comments_are_processed_after_the_answer() {
    let _state = setup_test();
    block_on(async {
        store_users_and_boards().await;
        store_two_articles().await;
        let article_id = ARTICLE_ID.into();
        assert_eq!(detail("SYSOP", FARTICLE_ID).await.unwrap().n_comments, 3);
        queue::close().await;
        let summary = stored_summary(&article_id).await;
        assert_ne!(summary.comments_update_nano_ts, NanoTS(0));
        assert_eq!(summary.n_comments, 3);

        // Without the queue the article is shown, but its content is not up to date.
        let farticle_id = "M.1608386280.A.BC9";
        let shown = detail("SYSOP", farticle_id).await.unwrap();
        assert!(!shown.content.is_empty());
        let summary = stored_summary(&"1VtWRel9".into()).await;
        assert_eq!(summary.content_mtime, NanoTS(0));
        assert!(read_at("SYSOP", WHO_AM_I, "1VtWRel9").await.is_some());
    });
}

#[test]
fn an_article_that_cannot_be_fetched_is_not_read() {
    let _state = setup_test();
    block_on(async {
        store_users_and_boards().await;
        store_two_articles().await;
        {
            let _without_content = Upstream::answers(|| {
                Ok(GetArticleResult {
                    mtime: FETCHED_AT,
                    ..Default::default()
                })
            });
            let missing = detail("SYSOP", FARTICLE_ID).await;
            assert_eq!(missing, Err(Failure::new(500, ERR_NO_ARTICLE)));
        }
        const IS_DOWN: Error = Error::new("go-pttbbs is down");
        let upstream = Upstream::answers(|| Err((503, IS_DOWN)));
        let down = detail("SYSOP", FARTICLE_ID).await;
        assert_eq!(down, Err(Failure::new(503, IS_DOWN)));
        // The lock is free: it is asked again.
        detail("SYSOP", FARTICLE_ID).await.unwrap_err();
        assert_eq!(upstream.n_requests(), 2);

        let unknown = detail("SYSOP", "M.1607937175.A.081").await;
        assert_eq!(unknown, Err(Failure::new(403, ERR_NO_ARTICLE)));
        assert_eq!(upstream.n_requests(), 2);
        assert_eq!(read_at("SYSOP", WHO_AM_I, ARTICLE_ID).await, None);
        assert_eq!(stored_summary(&ARTICLE_ID.into()).await.content_md5, "");
    });
}

#[test]
fn go_pttbbs_is_not_asked_for_an_article_that_may_not_be_read() {
    let _state = setup_test();
    block_on(async {
        store_over18_and_normal_boards().await;
        store_two_articles().await;
        let upstream = Upstream::sends("first", FETCHED_AT);
        let c = Context::default();
        let user = minor("chhsiao123");
        let params = GetArticleDetailParams {};
        let refused = get_article_detail(REMOTE_ADDR, &user, &params, &path(FARTICLE_ID), &c).await;
        assert_eq!(refused.unwrap_err().status_code, 403);
        let path = GetArticleBlocksPath {
            fboard_id: "WhoAmI".into(),
            farticle_id: FARTICLE_ID.into(),
        };
        let params = GetArticleBlocksParams::new();
        let refused = get_article_blocks(REMOTE_ADDR, &user, &params, &path, &c).await;
        assert_eq!(refused.unwrap_err().status_code, 403);

        mark_article_deleted(WHO_AM_I, ARTICLE_ID).await;
        let deleted = detail("SYSOP", FARTICLE_ID).await;
        assert_eq!(deleted, Err(Failure::new(403, ERR_NO_ARTICLE)));
        assert_eq!(upstream.n_requests(), 0);
        assert_eq!(read_at("chhsiao123", WHO_AM_I, ARTICLE_ID).await, None);
    });
}

#[test]
fn later_blocks_are_those_of_the_stored_content() {
    let _state = setup_test();
    block_on(async {
        store_users_and_boards().await;
        store_two_articles().await;
        let upstream = Upstream::sends("first", FETCHED_AT);
        let path = GetArticleBlocksPath {
            fboard_id: "WhoAmI".into(),
            farticle_id: FARTICLE_ID.into(),
        };
        let params = GetArticleBlocksParams {
            start_idx: "content^1".into(),
            ..GetArticleBlocksParams::new()
        };
        let (user, c) = (login_user("SYSOP"), Context::default());
        let got = get_article_blocks(REMOTE_ADDR, &user, &params, &path, &c).await;
        assert!(got.unwrap().content.is_empty());
        assert_eq!(upstream.n_requests(), 0);
        assert_eq!(read_at("SYSOP", WHO_AM_I, ARTICLE_ID).await, None);
    });
}

#[test]
fn an_owner_whose_name_cannot_be_read_makes_the_answer_null() {
    let _state = setup_test();
    block_on(async {
        store_users_and_boards().await;
        store_two_articles().await;
        let owner = bson_m! { "user_id" => "SYSOP".to_string() };
        let not_a_name = bson_m! { "nickname" => 5isize };
        USER_C
            .get()
            .update_one_only(&owner, &not_a_name)
            .await
            .unwrap();

        let target = "/board/WhoAmI/article/M.1608386280.A.BC9";
        let request = TestRequest::new(Method::GET, target);
        let handler = get(get_article_detail_wrapper);
        let response = request.send(GET_ARTICLE_R, handler).await;
        assert_eq!((response.status.as_u16(), &*response.body), (200, "null"));
    });
}

#[test]
fn the_title_says_that_this_is_a_development_server() {
    let _state = setup_test();
    block_on(async {
        store_users_and_boards().await;
        store_two_articles().await;
        SERVICE_MODE.set(DEV.into());
        let got = detail("SYSOP", FARTICLE_ID).await.unwrap();
        assert_eq!(got.title, "[測試]再來呢？～");
    });
}
