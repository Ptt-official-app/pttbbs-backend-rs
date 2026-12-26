use axum::http::Method;

use super::testinit::{TestRequest, TestResponse, setup_test};
use super::*;
use crate::go_test;
use crate::testutil::{block_on, serial};
use crate::types::{
    ACCESS_TOKEN_EXPIRE_TS_DURATION, ACCESS_TOKEN_NAME, CSRF_TOKEN, CSRF_TOKEN_TS,
    REFRESH_TOKEN_NAME,
};

const EXPIRED_TOKEN: &str = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJjbGkiOiIiLCJleHAiOjk0OTM0MjI4MTIsInN1YiI6IlNZU09QMiJ9.VbixNBxg4h5FCyTmvhtVzBJ4HsE5_va-MPZzR8TLaY8";

#[test]
fn test_create_csrf_token() {
    let t = go_test!("Test_createCSRFToken");
    let _serial = serial();
    t.run("", || {
        let got = create_csrf_token().unwrap();
        assert!(is_valid_csrf_token(&got), "{got}");
    });
}

#[test]
fn test_is_valid_csrf_token() {
    let t = go_test!("Test_isValidCSRFToken");
    let _serial = serial();
    let valid = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJjbGkiOiIiLCJleHAiOjEwNTk3MjIyMzQwLCJzdWIiOiIifQ.4Wr9FuxAve-kiHgt51-u4ewtI5CIkRk9tQQXbE5C8HU";
    for (raw, expected) in [
        (valid, true),
        (EXPIRED_TOKEN, false),
        ("invalid-raw", false),
    ] {
        t.run("", || assert_eq!(is_valid_csrf_token(raw), expected));
    }
}

fn temp_file(name: &str, content: &str) -> String {
    let directory = std::env::temp_dir().join(format!("pttbbs-api-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join(name);
    std::fs::write(&path, content).unwrap();
    path.to_str().unwrap().to_string()
}

fn request_with_cookie(cookie: &str) -> Context {
    let mut request = TestRequest::new(Method::GET, "/");
    if !cookie.is_empty() {
        request = request.header("cookie", &format!("{}={cookie}", CSRF_TOKEN.get()));
    }
    request.context()
}

#[test]
fn test_process_csrf_content() {
    let t = go_test!("Test_processCSRFContent");
    let _state = setup_test();
    let filename = temp_file("test.html", "token=__CSRFTOKEN__");
    let valid_token = create_csrf_token().unwrap();

    struct Case<'a> {
        name: &'a str,
        cookie: &'a str,
        want_reuse: bool,
        want_not_in_body: &'a str,
    }
    let case = |name, cookie| Case {
        name,
        cookie,
        want_reuse: false,
        want_not_in_body: "",
    };
    for tt in [
        case("no cookie", ""),
        Case {
            want_reuse: true,
            ..case("valid cookie is reused", &valid_token)
        },
        Case {
            want_not_in_body: "<script>",
            ..case(
                "invalid cookie is not reflected",
                "<script>alert(1)</script>",
            )
        },
        case("expired cookie is replaced", EXPIRED_TOKEN),
    ] {
        t.run_async(tt.name, async {
            let c = request_with_cookie(tt.cookie);
            let response = process_csrf_content(&filename, 60, &c).await;
            let response = TestResponse::read(response).await;
            assert_eq!(response.status, 200);
            assert_eq!(response.header("cache-control"), "private, max-age=60");

            let token = response.body.strip_prefix("token=").unwrap();
            assert!(is_valid_csrf_token(token), "{}", response.body);
            assert_eq!(token == tt.cookie, tt.want_reuse);
            if !tt.want_not_in_body.is_empty() {
                assert!(!response.body.contains(tt.want_not_in_body));
            }
        });
    }
    std::fs::remove_file(filename).unwrap();
}

#[test]
fn test_process_csrf_content_file_not_found() {
    let _t = go_test!("Test_processCSRFContentFileNotFound");
    let _state = setup_test();
    let c = request_with_cookie("");
    let response = block_on(process_csrf_content("target/not-exists.html", 60, &c));
    assert_eq!(response.status(), 404);
}

#[test]
fn test_set_cookie_same_site_lax() {
    let _t = go_test!("TestSetCookieSameSiteLax");
    let _serial = serial();
    let c = TestRequest::new(Method::GET, "/").context();
    let expire = ACCESS_TOKEN_EXPIRE_TS_DURATION.get();
    set_cookie(&c, &ACCESS_TOKEN_NAME.get(), "test-token", expire, true);
    remove_cookie(&c, &REFRESH_TOKEN_NAME.get(), true);

    let response = process_result(&c, Ok(NoParams {}), &Default::default());
    let cookies: Vec<&str> = response
        .headers()
        .get_all("set-cookie")
        .iter()
        .map(|cookie| cookie.to_str().unwrap())
        .collect();
    assert_eq!(
        cookies,
        [
            "token=test-token; Path=/; Max-Age=86400; HttpOnly; Secure; SameSite=Lax",
            "refresh_token=; Path=/; Max-Age=0; HttpOnly; Secure; SameSite=Lax",
        ]
    );
}

#[test]
fn a_csrf_token_has_no_leeway_after_its_expiration() {
    let _state = setup_test();
    let csrf_token_ts = CSRF_TOKEN_TS.get();
    for (seconds, is_valid) in [(5, true), (-2, false)] {
        CSRF_TOKEN_TS.set(seconds);
        let is_valid_now = is_valid_csrf_token(&create_csrf_token().unwrap());
        assert_eq!(is_valid_now, is_valid, "{seconds}");
    }
    CSRF_TOKEN_TS.set(csrf_token_ts);
}

#[test]
fn only_the_server_itself_is_local() {
    for remote_addr in ["127.0.0.1", "::1", "localhost"] {
        assert!(is_local_remote_addr(remote_addr), "{remote_addr}");
    }
    for remote_addr in [
        "",
        "127.0.0.2",
        "192.0.2.1",
        "::ffff:127.0.0.1",
        "127.0.0.1:80",
    ] {
        assert!(!is_local_remote_addr(remote_addr), "{remote_addr}");
    }
}
