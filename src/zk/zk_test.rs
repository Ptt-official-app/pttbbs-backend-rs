use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

use axum::body::{Body, to_bytes};
use axum::http::header::{
    ACCESS_CONTROL_ALLOW_ORIGIN, AUTHORIZATION, CONTENT_TYPE, COOKIE, HOST, SET_COOKIE,
};
use axum::http::{Request, StatusCode};

use super::{new_zk_link_verify_proxy, new_zk_proxy};
use crate::go_test;
use crate::testutil::block_on;
use crate::testutil::http_server::{Answer, HttpServer};
use crate::types::testinit::set_is_test;
use crate::types::{ZK_PREFIX, ZK_RESPONSE_HEADER_TIMEOUT_TS};

const PEER: IpAddr = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1));

/// Puts the config back.
struct ConfigGuard;

impl Drop for ConfigGuard {
    fn drop(&mut self) {
        ZK_PREFIX.reset();
        ZK_RESPONSE_HEADER_TIMEOUT_TS.reset();
    }
}

#[test]
fn test_new_zk_proxy_does_not_forward_session() {
    let t = go_test!("TestNewZKProxyDoesNotForwardSession");
    let _state = set_is_test();
    let _config = ConfigGuard;

    let upstream = HttpServer::start(|_| Answer {
        headers: vec![
            ("set-cookie", "upstream=1".to_string()),
            ("access-control-allow-origin", "*".to_string()),
        ],
        ..Answer::new(200, r#"{"verified":false}"#)
    });
    ZK_PREFIX.set(upstream.url.clone());

    let proxies = [
        ("zk", new_zk_proxy()),
        ("link-verify", new_zk_link_verify_proxy()),
    ];
    for (name, proxy) in proxies {
        t.run_async(name, async {
            let request = Request::get("/challenge/test")
                .header(HOST, "example.com")
                .header(AUTHORIZATION, "bearer access-token")
                .header(COOKIE, "token=access-token; refresh_token=refresh-token")
                .header("X-CSRFToken", "csrf-token")
                .header(CONTENT_TYPE, "application/json")
                .body(Body::empty())
                .unwrap();
            let response = proxy.handle(request, PEER, None).await;

            assert_eq!(response.status(), StatusCode::OK);
            let received = upstream.received_one();
            assert_eq!(received.target, "/challenge/test");
            assert_eq!(received.header("authorization"), "");
            assert_eq!(received.header("cookie"), "");
            assert_eq!(received.header("x-csrftoken"), "");
            assert_eq!(received.header("content-type"), "application/json");
            assert_eq!(received.header("x-forwarded-host"), "example.com");
            assert_eq!(received.header("x-forwarded-for"), "192.0.2.1");

            assert!(!response.headers().contains_key(SET_COOKIE));
            assert!(!response.headers().contains_key(ACCESS_CONTROL_ALLOW_ORIGIN));
            let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
            assert_eq!(body, r#"{"verified":false}"#);
        });
    }
}

#[test]
fn test_new_zk_proxy_times_out_on_hanging_upstream() {
    let _t = go_test!("TestNewZKProxyTimesOutOnHangingUpstream");
    let _state = set_is_test();
    let _config = ConfigGuard;

    let upstream = HttpServer::start(|_| Answer {
        delay: Duration::from_secs(60),
        ..Answer::new(200, "")
    });
    ZK_PREFIX.set(upstream.url.clone());
    ZK_RESPONSE_HEADER_TIMEOUT_TS.set(1);

    let proxy = new_zk_proxy();

    let request = Request::get("/challenge/test").body(Body::empty()).unwrap();
    let response = block_on(async {
        let response = proxy.handle(request, PEER, None);
        tokio::time::timeout(Duration::from_secs(5), response).await
    });
    let response = response.expect("proxy did not time out");
    assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
}
