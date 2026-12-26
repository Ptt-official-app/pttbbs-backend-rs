use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

use axum::http::HeaderMap;
use reqwest::Method;

use super::client::Request;
use super::http::http_process;
use super::*;
use crate::gocompat::Map;
use crate::gocompat::error::Result;
use crate::metrics::ROUTE_NONE;
use crate::testutil::http_server::{Answer, HttpServer};
use crate::testutil::{block_on, serial};
use crate::types::{ACCESS_TOKEN_NAME, EXPIRE_HTTP_REQUEST_TS, GO_PTTBBS_PREFIX};
use crate::{go_struct, go_test};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct TestBackendParams {
        pub start_idx: String => StartIdx json:"start_idx" url:"start_idx";
        pub max: isize => Max json:"max" url:"max";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct TestBackendResult {
        pub total: isize => Total json:"total";
    }
}

type Answered = (isize, Result<TestBackendResult>);

/// Serves every request with the status and body, with `GO_PTTBBS_PREFIX` pointing at it.
fn start_fake_go_pttbbs(status_code: u16, body: &str) -> HttpServer {
    let server = HttpServer::answering(status_code, body);
    GO_PTTBBS_PREFIX.set(format!("{}/v1", server.url));
    server
}

fn params() -> TestBackendParams {
    TestBackendParams {
        start_idx: "123@abc".into(),
        max: 2,
    }
}

fn get(c: Option<&RequestContext>, url: &str) -> Answered {
    block_on(backend_get(c, url, &NO_PARAMS, BTreeMap::new()))
}

fn total(total: isize) -> Answered {
    (200, Ok(TestBackendResult { total }))
}

fn error_text(answered: Answered) -> (isize, String) {
    (answered.0, answered.1.unwrap_err().to_string())
}

fn context(authorization: &str, cookie: &str) -> RequestContext {
    let mut headers = HeaderMap::new();
    if !authorization.is_empty() {
        headers.insert("Authorization", authorization.parse().unwrap());
    }
    if !cookie.is_empty() {
        let cookie = format!("{}={cookie}", ACCESS_TOKEN_NAME.get());
        headers.insert("Cookie", cookie.parse().unwrap());
    }
    RequestContext {
        client_ip: "192.0.2.1".into(),
        headers,
        route: "/api/test".into(),
    }
}

#[test]
fn test_backend_get_sends_params_as_query_under_go_pttbbs_prefix() {
    let _t = go_test!("TestBackendGet_sendsParamsAsQueryUnderGoPTTBBSPrefix");
    let _serial = serial();
    let server = start_fake_go_pttbbs(200, r#"{"total":3}"#);

    let url = "/board/1_test1/articles";
    let got: Answered = block_on(backend_get(None, url, &params(), BTreeMap::new()));

    assert_eq!(got, total(3));
    let request = server.received_one();
    assert_eq!(request.method, "GET");
    assert_eq!(
        request.target,
        "/v1/board/1_test1/articles?max=2&start_idx=123%40abc"
    );
}

#[test]
fn test_backend_post_sends_params_as_json_body() {
    let _t = go_test!("TestBackendPost_sendsParamsAsJSONBody");
    let _serial = serial();
    let server = start_fake_go_pttbbs(200, r#"{"total":3}"#);

    let url = "/board/1_test1/article";
    let got: Answered = block_on(backend_post(None, url, &params(), BTreeMap::new()));

    assert_eq!(got, total(3));
    let request = server.received_one();
    assert_eq!(request.method, "POST");
    assert_eq!(request.target, "/v1/board/1_test1/article");
    assert_eq!(request.body, r#"{"start_idx":"123@abc","max":2}"#);
    assert_eq!(request.header("Content-Type"), "application/json");
}

#[test]
fn test_backend_get_absolute_url_is_not_prefixed() {
    let _t = go_test!("TestBackendGet_absoluteURLIsNotPrefixed");
    let _serial = serial();
    let server = HttpServer::answering(200, r#"{"total":1}"#);

    let got = get(None, &format!("{}/other/path", server.url));

    assert_eq!(got, total(1));
    assert_eq!(server.received_one().target, "/other/path?");
}

#[test]
fn test_backend_get_without_gin_context_sends_local_forwarded_for() {
    let _t = go_test!("TestBackendGet_withoutGinContextSendsLocalForwardedFor");
    let _serial = serial();
    let server = start_fake_go_pttbbs(200, r#"{"total":1}"#);

    assert_eq!(get(None, "/version"), total(1));

    let request = server.received_one();
    assert_eq!(request.header("X-Forwarded-For"), "127.0.0.1");
    assert_eq!(request.header("Authorization"), "");
}

#[test]
fn test_backend_get_forwards_client_ip_and_authorization_header() {
    let _t = go_test!("TestBackendGet_forwardsClientIPAndAuthorizationHeader");
    let _serial = serial();
    let server = start_fake_go_pttbbs(200, r#"{"total":1}"#);

    let c = context("Bearer header-token", "cookie-token");
    assert_eq!(get(Some(&c), "/version"), total(1));

    let request = server.received_one();
    assert_eq!(request.header("X-Forwarded-For"), "192.0.2.1");
    assert_eq!(request.header("Authorization"), "Bearer header-token");
}

#[test]
fn test_backend_get_forwards_access_token_cookie_as_bearer() {
    let _t = go_test!("TestBackendGet_forwardsAccessTokenCookieAsBearer");
    let _serial = serial();
    let server = start_fake_go_pttbbs(200, r#"{"total":1}"#);

    assert_eq!(
        get(Some(&context("", "cookie-token")), "/version"),
        total(1)
    );

    let request = server.received_one();
    assert_eq!(request.header("Authorization"), "Bearer cookie-token");
}

#[test]
fn test_backend_get_passes_through_error_status_and_msg() {
    let _t = go_test!("TestBackendGet_passesThroughErrorStatusAndMsg");
    let _serial = serial();
    let _server = start_fake_go_pttbbs(403, r#"{"Msg":"no permission"}"#);

    let got = error_text(get(None, "/version"));
    assert_eq!(got, (403, "no permission".into()));
}

#[test]
fn test_backend_get_error_status_with_non_json_body_uses_body_as_msg() {
    let _t = go_test!("TestBackendGet_errorStatusWithNonJSONBodyUsesBodyAsMsg");
    let _serial = serial();
    let _server = start_fake_go_pttbbs(502, "bad gateway");

    let got = error_text(get(None, "/version"));
    assert_eq!(got, (502, "bad gateway".into()));
}

#[test]
fn test_backend_get_invalid_json_result_returns_501() {
    let _t = go_test!("TestBackendGet_invalidJSONResultReturns501");
    let _serial = serial();
    let _server = start_fake_go_pttbbs(200, "not json");

    let got = error_text(get(None, "/version"));
    let error = "invalid character 'o' in literal null (expecting 'u')";
    assert_eq!(got, (501, error.into()));
}

#[test]
fn test_backend_get_unreachable_backend_returns_500() {
    let _t = go_test!("TestBackendGet_unreachableBackendReturns500");
    let _serial = serial();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    drop(listener);

    let got = error_text(get(None, &format!("http://{address}/version")));
    let error = format!(
        "Get \"http://{address}/version?\": dial tcp {address}: connect: connection refused"
    );
    assert_eq!(got, (500, error));
}

#[test]
fn test_get_access_token() {
    let t = go_test!("TestGetAccessToken");
    let _serial = serial();
    let tests = [
        ("bearer header", "Bearer header-token", "", "header-token"),
        (
            "header wins over cookie",
            "Bearer header-token",
            "cookie-token",
            "header-token",
        ),
        ("cookie without header", "", "cookie-token", "cookie-token"),
        ("neither", "", "", ""),
        ("not a bearer token", "Basic dXNlcjpwYXNz", "", ""),
        ("header without token", "Bearer", "", ""),
    ];
    for (name, authorization, cookie_token, expected) in tests {
        t.run(name, || {
            let c = context(authorization, cookie_token);
            assert_eq!(get_access_token(&c), expected);
        });
    }
}

#[test]
fn test_merge_url() {
    let t = go_test!("TestMergeURL");
    let url_map = HashMap::from([("bid", "test1".to_string())]);
    let tests = [
        ("/board/:bid/test", "/board/test1/test"),
        ("/board/:bid", "/board/test1"),
        ("/board/:bidtest", "/board/"),
        ("/board/:b/:bid", "/board//test1"),
    ];
    for (url, expected) in tests {
        t.run("", || assert_eq!(merge_url(&url_map, url), expected));
    }
}

#[test]
fn test_http_process_respects_configured_timeout() {
    let _t = go_test!("Test_httpProcess_respectsConfiguredTimeout");
    let _serial = serial();
    EXPIRE_HTTP_REQUEST_TS.set(10);
    let server = HttpServer::start(|_| Answer {
        delay: Duration::from_millis(3500),
        ..Answer::new(200, r#"{"ok":true}"#)
    });

    let request = Request::new(Method::GET, &server.url, None).unwrap();
    let mut result: Map<String, bool> = Map::default();
    let headers = BTreeMap::new();
    let got = block_on(http_process(&request, &headers, &mut result, ROUTE_NONE));

    EXPIRE_HTTP_REQUEST_TS.reset();
    assert_eq!(got, (200, Ok(())));
    assert_eq!(result, Map::from_iter([("ok".to_string(), true)]));
}

/// `http.Request.Cookie`: the first valid cookie of the name, without unescaping.
#[test]
fn cookies_are_read_like_go() {
    let tests = [
        ("a=1; b=2", "b", "2"),
        ("a=1;;  b = 2 ; b=3", "b", " 2"),
        ("b=%20x", "b", "%20x"),
        (r#"b="quoted""#, "b", "quoted"),
        (r#"b="; b=2"#, "b", "2"),
        (r#"b=a\b; b=2"#, "b", "2"),
        ("b", "b", ""),
        ("b=a=b", "b", "a=b"),
        ("B=1", "b", ""),
        ("", "b", ""),
    ];
    for (header, name, expected) in tests {
        let mut c = RequestContext::default();
        c.headers.insert("Cookie", header.parse().unwrap());
        assert_eq!(get_cookie(&c, name), expected, "{header}");
    }

    let mut c = RequestContext::default();
    c.headers
        .insert("Cookie", "b=1;".repeat(3000).parse().unwrap());
    assert_eq!(get_cookie(&c, "b"), "");
}

#[test]
fn a_replaced_backend_gets_the_route_and_the_typed_params() {
    let _serial = serial();
    let _backend = replace_backend(std::sync::Arc::new(
        |url: &str, params: &dyn std::any::Any, result: &mut dyn std::any::Any| {
            assert_eq!(url, "/board/1_test1/articles");
            let params: &TestBackendParams = params.downcast_ref().unwrap();
            let result: &mut Option<TestBackendResult> = result.downcast_mut().unwrap();
            *result = Some(TestBackendResult { total: params.max });
            (200, Ok(()))
        },
    ));

    let url = "/board/1_test1/articles";
    let got: Answered = block_on(backend_get(None, url, &params(), BTreeMap::new()));
    assert_eq!(got, total(2));
}
