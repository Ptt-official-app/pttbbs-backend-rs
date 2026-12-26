use std::sync::{Arc, Mutex};

use axum::response::IntoResponse;

use super::router::{init_gin_cors, new_gin_engine};
use super::testinit::{PEER, Settings, answer, list, request};
use crate::api::ApiRequest;
use crate::go_test;
use crate::testutil::{block_on, serial};
use crate::types::{ALLOW_ORIGINS, TRUSTED_PROXIES};

const HOST: (&str, &str) = ("Host", "example.com");

#[test]
fn test_new_gin_engine_trusted_proxies() {
    let t = go_test!("Test_newGinEngine_trustedProxies");
    let _serial = serial();
    let _settings = Settings;

    let tests: [(&str, &[&str], &str, &str, &str); 3] = [
        (
            "untrusted peer cannot spoof",
            &["127.0.0.1", "::1"],
            "203.0.113.7:1234",
            "127.0.0.1",
            "203.0.113.7",
        ),
        (
            "trusted proxy forwards client ip",
            &["127.0.0.1", "::1"],
            "127.0.0.1:1234",
            "203.0.113.7",
            "203.0.113.7",
        ),
        (
            "empty list trusts nobody",
            &[""],
            "127.0.0.1:1234",
            "203.0.113.7",
            "127.0.0.1",
        ),
    ];
    for (name, trusted_proxies, remote_addr, xff, want_ip) in tests {
        t.run_async(name, async {
            TRUSTED_PROXIES.set(list(trusted_proxies));

            let mut router = new_gin_engine().unwrap();
            let got = Arc::<Mutex<String>>::default();
            let shared = got.clone();
            router.get("/ip", async move |request: ApiRequest| {
                *shared.lock().unwrap() = request.context.client_ip().to_string();
            });

            let headers = [HOST, ("X-Forwarded-For", xff)];
            let request = request("GET", "/ip", &headers);
            answer(&Arc::new(router), remote_addr, request).await;

            assert_eq!(*got.lock().unwrap(), want_ip);
        });
    }

    TRUSTED_PROXIES.set(list(&["not-an-ip"]));
    assert!(new_gin_engine().is_err());
}

#[test]
fn test_new_gin_engine_security_headers() {
    let _t = go_test!("Test_newGinEngine_securityHeaders");
    let _serial = serial();

    let mut router = new_gin_engine().unwrap();
    router.get("/test", async || "ok");
    router.no_route(async || "index.html");
    let router = Arc::new(router);

    for path in ["/test", "/no-such-route"] {
        let answer = block_on(answer(&router, PEER, request("GET", path, &[HOST])));

        assert_eq!(answer.header("x-content-type-options"), "nosniff", "{path}");
        assert_eq!(answer.header("x-frame-options"), "SAMEORIGIN", "{path}");
        let policy = answer.header("content-security-policy");
        assert_eq!(policy, "frame-ancestors 'self'", "{path}");
    }
}

#[test]
fn test_init_gin_cors() {
    let t = go_test!("Test_initGinCORS");
    let _serial = serial();
    let _settings = Settings;

    let tests: [(&str, &[&str], &str, bool); 4] = [
        ("wildcard", &["*"], "http://a.example", true),
        ("empty list allows all", &[], "http://a.example", true),
        (
            "listed origin",
            &["http://a.example"],
            "http://a.example",
            true,
        ),
        (
            "unlisted origin",
            &["http://a.example"],
            "http://b.example",
            false,
        ),
    ];
    for (name, allow_origins, origin, want_allowed) in tests {
        t.run_async(name, async {
            ALLOW_ORIGINS.set(list(allow_origins));

            let mut router = new_gin_engine().unwrap();
            init_gin_cors(&mut router);
            router.get("/", async || ().into_response());

            let request = request("GET", "/", &[HOST, ("Origin", origin)]);
            let answer = answer(&Arc::new(router), PEER, request).await;

            let allowed = answer.header("access-control-allow-origin");
            assert_eq!(!allowed.is_empty(), want_allowed);
        });
    }
}
