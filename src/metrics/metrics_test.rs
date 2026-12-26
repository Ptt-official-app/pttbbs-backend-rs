use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::extract::Request;
use axum::http::{HeaderMap, StatusCode};
use tokio::net::TcpListener;
use tonic::Status;

use super::*;
use crate::gin::{Engine, TrustedProxies};
use crate::go_test;
use crate::testutil::{block_on, serial};

fn new_test_router() -> Arc<Engine> {
    let mut router = Engine::new(TrustedProxies::default(), HeaderMap::new());
    router.get("/test/board/:bid", async || "ok");
    router.get("/test/panic", async || {
        if true {
            panic!("test panic");
        }
    });
    router.no_route(async || "index.html");
    Arc::new(router)
}

async fn serve_request(router: &Arc<Engine>, method: &str, path: &str) -> StatusCode {
    let request = Request::builder().method(method).uri(path);
    let request = request.header("Host", "example.com");
    let request = request.body(Body::empty()).unwrap();
    let peer = "192.0.2.1:1234".parse().unwrap();
    router.clone().answer(peer, request).await.status()
}

fn requests_total(method: &str, route: &str, code: &str) -> f64 {
    METRICS
        .http_requests_total
        .with_label_values(&[method, route, code])
        .get()
}

#[test]
fn test_gin_middleware() {
    let t = go_test!("TestGinMiddleware");
    let _serial = serial();
    let router = new_test_router();

    let tests: [(&str, &[&str], &str, &str, f64); 3] = [
        (
            "labels by route template, not raw path",
            &["/test/board/1", "/test/board/2"],
            "/test/board/:bid",
            "200",
            2.0,
        ),
        (
            "recovered panic counts as 500",
            &["/test/panic"],
            "/test/panic",
            "500",
            1.0,
        ),
        (
            "unmatched paths share one label",
            &["/some/spa/path", "/another/path"],
            ROUTE_NO_ROUTE,
            "200",
            2.0,
        ),
    ];
    for (name, paths, route, code, expected) in tests {
        t.run_async(name, async {
            let before = requests_total("GET", route, code);
            for each in paths {
                serve_request(&router, "GET", each).await;
            }
            let after = requests_total("GET", route, code);
            assert_eq!(after - before, expected);
        });
    }

    assert_eq!(METRICS.http_requests_in_flight.get(), 0.0);
}

#[test]
fn test_route_label() {
    let _t = go_test!("TestRouteLabel");
    assert_eq!(route_label(None), ROUTE_NONE);
}

#[test]
fn test_gin_middleware_non_standard_method() {
    let _t = go_test!("TestGinMiddlewareNonStandardMethod");
    let _serial = serial();
    let router = new_test_router();
    let methods = ["X0001", "X0002", "X0003"];

    let before = requests_total(METHOD_OTHER, ROUTE_NO_ROUTE, "200");
    block_on(async {
        for method in methods {
            serve_request(&router, method, "/").await;
        }
    });
    let after = requests_total(METHOD_OTHER, ROUTE_NO_ROUTE, "200");
    assert_eq!(after - before, 3.0);

    for method in methods {
        assert_eq!(requests_total(method, ROUTE_NO_ROUTE, "200"), 0.0);
    }
}

#[test]
fn a_wrong_method_is_no_route() {
    let _serial = serial();
    let before = requests_total("DELETE", ROUTE_NO_ROUTE, "200");
    block_on(serve_request(&new_test_router(), "DELETE", "/test/board/1"));
    let after = requests_total("DELETE", ROUTE_NO_ROUTE, "200");
    assert_eq!(after - before, 1.0);
}

#[test]
fn test_method_label() {
    let _t = go_test!("TestMethodLabel");
    assert_eq!(method_label("GET"), "GET");
    assert_eq!(method_label("OPTIONS"), "OPTIONS");
    assert_eq!(method_label("X0001"), METHOD_OTHER);
    assert_eq!(method_label("get"), METHOD_OTHER);
}

#[test]
fn test_unary_client_interceptor() {
    let t = go_test!("TestUnaryClientInterceptor");
    const METHOD: &str = "/test.Service/Test";

    let tests = [
        ("ok", None, "OK"),
        (
            "unavailable",
            Some(Status::unavailable("down")),
            "Unavailable",
        ),
    ];
    for (name, error, code) in tests {
        t.run_async(name, async {
            let count = || {
                METRICS
                    .grpc_client_requests_total
                    .with_label_values(&[METHOD, code])
                    .get()
            };
            let before = count();
            let call = async { error.clone().map_or(Ok(()), Err) };
            let result = unary_client_interceptor(METHOD, call).await;
            assert_eq!(
                result.map_err(|e| (e.code(), e.message().to_string())),
                error.map_or(Ok(()), |e| Err((e.code(), e.message().to_string())))
            );
            assert_eq!(count() - before, 1.0);
        });
    }
}

#[test]
fn test_observe_go_pttbbs() {
    let t = go_test!("TestObserveGoPTTBBS");
    const ROUTE: &str = "/test/gopttbbs";

    for (name, status_code, code) in [("response", 403, "403"), ("no response", 0, CODE_ERROR)] {
        t.run(name, || {
            let count = || {
                METRICS
                    .gopttbbs_requests_total
                    .with_label_values(&[ROUTE, "POST", code])
                    .get()
            };
            let before = count();
            observe_go_pttbbs(ROUTE, "POST", status_code, Duration::from_millis(1));
            assert_eq!(count() - before, 1.0);
        });
    }
}

/// The other checks of `TestHandler`; see `tests/exceptions/metrics.txt`.
#[test]
fn the_server_exports_the_metrics() {
    let _serial = serial();
    set_build_info("v-test", "abc123");
    let body = block_on(async {
        serve_request(&new_test_router(), "GET", "/test/board/1").await;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async { axum::serve(listener, router()).await });
        let url = format!("http://{address}{METRICS_R}");
        let response = reqwest::get(url).await.unwrap();
        assert_eq!(response.status(), 200);
        response.text().await.unwrap()
    });

    for each in [
        r#"pttbbs_backend_build_info{git_version="abc123",version="v-test"} 1"#,
        r#"pttbbs_backend_http_requests_total{code="200",method="GET",route="/test/board/:bid"}"#,
        "pttbbs_backend_http_request_duration_seconds_bucket",
        "process_cpu_seconds_total",
    ] {
        assert!(body.contains(each), "{each} is not in {body}");
    }
}
