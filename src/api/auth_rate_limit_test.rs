use axum::middleware::from_fn;
use axum::routing::post;

use super::testinit::{TestRequest, setup_test};
use super::*;
use crate::go_test;
use crate::testutil::block_on;
use crate::types::AUTH_RATE_LIMIT_PER_IP;

#[test]
fn test_auth_rate_limit_by_ip() {
    let _t = go_test!("TestAuthRateLimitByIP");
    let _state = setup_test();
    let original_limit = AUTH_RATE_LIMIT_PER_IP.replace(3);

    let post_from = |client_ip: &'static str| {
        let request = TestRequest::post("/login", &NoParams {}).client_ip(client_ip);
        let login = post(async || "ok").layer(from_fn(auth_rate_limit_by_ip));
        block_on(request.send("/login", login))
    };
    for _ in 0..3 {
        assert_eq!(post_from("203.0.113.7").status, 200);
    }
    let refused = post_from("203.0.113.7");
    assert_eq!(refused.status, 429);
    assert_eq!(
        refused.body,
        r#"{"Msg":"too many attempts","tokenuser":""}"#
    );

    // other clients are not affected.
    assert_eq!(post_from("203.0.113.8").status, 200);

    AUTH_RATE_LIMIT_PER_IP.set(original_limit);
}
