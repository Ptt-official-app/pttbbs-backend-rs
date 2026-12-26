use std::any::Any;
use std::sync::{Arc, Mutex, MutexGuard};

use super::*;
use crate::testutil::http_server::{Answer, HttpServer, ReceivedRequest};
use crate::testutil::{block_on, serial};
use crate::types::{
    LEMMY_ADMIN, LEMMY_ADMIN_PASSWORD, LEMMY_PREFIX, NanoTS, PTTBBS_LEMMY_PREFIX, Time8861,
    now_nano_ts,
};
use crate::utils::{RequestContext, replace_backend};

const COMMUNITY: &str = r#"{
    "discussion_languages": [0, 37],
    "community_view": {
        "tags": [{"color": "color01", "deleted": true, "published_at": "2026-01-02T03:04:05Z", "community_id": 7, "name": "tag"}],
        "can_mod": true,
        "community_actions": {"follow_state": "accepted", "followed_at": "2026-01-02T03:04:05Z"},
        "community": {"id": 7, "name": "test1", "ap_id": "http://localhost/c/test1", "nsfw": true, "post_upvotes": "all", "visibility": "public", "summary": null}
    }
}"#;

/// Starts without a token, with `server` as Lemmy and its login service.
struct State {
    _serial: MutexGuard<'static, ()>,
    server: HttpServer,
}

impl State {
    fn new(answer: impl Fn(&ReceivedRequest) -> Answer + Send + Sync + 'static) -> Self {
        let _serial = serial();
        let server = HttpServer::start(answer);
        LEMMY_PREFIX.set(format!("{}/lemmy", server.url));
        PTTBBS_LEMMY_PREFIX.set(format!("{}/login", server.url));
        LEMMY_ADMIN.set("admin".into());
        LEMMY_ADMIN_PASSWORD.set("password".into());
        State { _serial, server }
    }

    /// Method, target and Authorization of the requests since the last call.
    fn received(&self) -> Vec<String> {
        let requests = self.server.received().into_iter();
        let summary =
            |r: ReceivedRequest| format!("{} {} {}", r.method, r.target, r.header("Authorization"));
        requests.map(summary).collect()
    }
}

impl Drop for State {
    fn drop(&mut self) {
        LEMMY_PREFIX.reset();
        PTTBBS_LEMMY_PREFIX.reset();
        LEMMY_ADMIN.reset();
        LEMMY_ADMIN_PASSWORD.reset();
        LEMMY_ADMIN_TOKEN.reset();
        LEMMY_ADMIN_TOKEN_NS.reset();
    }
}

fn answer(request: &ReceivedRequest) -> Answer {
    match &*request.target {
        "/lemmy/account/auth/login" => Answer::new(200, r#"{"jwt":"admin-jwt"}"#),
        "/lemmy/community" => Answer::new(200, COMMUNITY),
        "/login/pttbbs-lemmy/token" => Answer::new(200, r#"{"jwt":"user-jwt"}"#),
        _ => Answer::new(404, ""),
    }
}

#[test]
fn a_board_is_created_after_a_login() {
    let state = State::new(answer);

    let got = block_on(try_create_board("test1", "測試 <1>", true, None)).unwrap();

    let requests = state.server.received();
    let bodies: Vec<&str> = requests.iter().map(|request| &*request.body).collect();
    assert_eq!(
        bodies,
        [
            r#"{"username_or_email":"admin","password":"password","stay_logged_in":true}"#,
            r#"{"name":"test1","title":"測試 \u003c1\u003e","nsfw":true}"#,
        ]
    );
    let targets: Vec<&str> = requests.iter().map(|request| &*request.target).collect();
    assert_eq!(targets, ["/lemmy/account/auth/login", "/lemmy/community"]);
    assert_eq!(requests[0].header("Authorization"), "");
    assert_eq!(requests[1].header("Authorization"), "Bearer admin-jwt");
    assert_eq!(requests[1].header("Content-Type"), "application/json");

    let time = Time8861("2026-01-02T03:04:05Z".into());
    assert_eq!(&got.discussion_languages[..], [0, 37]);
    let view = got.community_view;
    assert!(view.can_modify);
    assert_eq!(view.tags[0].published_at, time);
    assert_eq!(view.community_actions.followed_at, time);
    assert_eq!(view.community.id, CommunityId(7));
    assert_eq!(
        view.community.ap_id,
        DbURL("http://localhost/c/test1".into())
    );
    assert_eq!(view.community.post_upvotes, VoteSettings("all".into()));
    assert_eq!(view.community.summary, "");
}

#[test]
fn the_admin_token_is_used_for_an_hour() {
    let state = State::new(answer);
    let login = "POST /lemmy/account/auth/login ";
    let token = "POST /login/pttbbs-lemmy/token Bearer admin-jwt";

    for _ in 0..2 {
        let got = block_on(try_lemmy_get_token("test1", None));
        assert_eq!(got, Ok("user-jwt".to_string()));
    }
    assert_eq!(state.received(), [login, token, token]);

    LEMMY_ADMIN_TOKEN_NS.set(NanoTS(now_nano_ts().0 - LEMMY_ADMIN_TOKEN_REFRESH_NS.0));
    block_on(try_lemmy_get_token("test1", None)).unwrap();
    assert_eq!(state.received(), [login, token]);
}

#[test]
fn the_username_is_sent_for_a_token() {
    let state = State::new(answer);
    block_on(lemmy_get_token("test1", None)).unwrap();
    assert_eq!(state.server.received_one().body, r#"{"username":"test1"}"#);
}

/// cron, the only caller, has no request context.
#[test]
fn the_authorization_of_a_request_context_is_sent() {
    let state = State::new(answer);
    let mut c = RequestContext::default();
    let authorization = "Bearer context".parse().unwrap();
    c.headers.insert("Authorization", authorization);
    block_on(try_create_board("test1", "title", false, Some(&c))).unwrap();
    assert_eq!(
        state.received(),
        [
            "POST /lemmy/account/auth/login Bearer context",
            "POST /lemmy/community Bearer context"
        ]
    );
}

/// `backend_post` already returns an error for it, not `ERR_INVALID_BACKEND_STATUS_CODE`.
#[test]
fn an_error_status_is_returned_without_another_login() {
    let state = State::new(|request| match &*request.target {
        "/lemmy/account/auth/login" => answer(request),
        _ => Answer::new(401, r#"{"error":"incorrect_login"}"#),
    });
    let error = block_on(try_create_board("test1", "title", false, None)).unwrap_err();
    assert_eq!(error.to_string(), "");
    let error = block_on(try_lemmy_get_token("test1", None)).unwrap_err();
    assert_eq!(error.to_string(), "");
    assert_eq!(state.received().len(), 3);
}

#[test]
fn a_failed_login_keeps_the_old_token() {
    let state = State::new(|_| Answer::new(500, "down"));
    LEMMY_ADMIN_TOKEN.set("old".into());
    let error = block_on(try_create_board("test1", "title", false, None)).unwrap_err();
    assert_eq!(error.to_string(), "down");
    assert_eq!(state.received().len(), 1);
    assert_eq!(LEMMY_ADMIN_TOKEN.get(), "old");
    assert_eq!(LEMMY_ADMIN_TOKEN_NS.get(), NanoTS(0));
}

/// Only a replaced backend can answer like this.
#[test]
fn a_status_other_than_200_without_an_error_logs_in_again() {
    let _state = State::new(answer);
    let urls: Arc<Mutex<Vec<String>>> = Arc::default();
    let log = urls.clone();
    let _backend = replace_backend(Arc::new(
        move |url: &str, _: &dyn Any, result: &mut dyn Any| {
            let mut log = log.lock().unwrap();
            log.push(url.rsplit('/').next().unwrap().to_string());
            if let Some(result) = result.downcast_mut::<Option<CreateBoardResult>>() {
                *result = Some(CreateBoardResult::default());
                return (if log.len() == 2 { 401 } else { 200 }, Ok(()));
            }
            *result.downcast_mut().unwrap() = Some(LoginResult::default());
            (200, Ok(()))
        },
    ));
    let got = block_on(try_create_board("test1", "title", false, None));
    assert_eq!(got, Ok(CreateBoardResult::default()));
    let urls = urls.lock().unwrap();
    assert_eq!(*urls, ["login", "community", "login", "community"]);
}
