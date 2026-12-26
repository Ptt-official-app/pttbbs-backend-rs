use axum::http::Method;

use super::testinit::{TestRequest, TestResponse};
use super::*;
use crate::go_test;
use crate::gocompat::Error;
use crate::pttbbs::bbs::UUserID;
use crate::testutil::block_on;

fn failure(status_code: isize, error: Option<Error>) -> ApiResult<NoParams> {
    Err(Failure { status_code, error })
}

#[test]
fn test_process_result_nil_err() {
    let _t = go_test!("Test_processResultNilErr");
    for (status_code, text) in [
        (400, "Bad Request"),
        (403, "Forbidden"),
        (500, "Internal Server Error"),
    ] {
        let c = TestRequest::new(Method::GET, "/").context();
        let response = process_result(&c, failure(status_code, None), &UUserID::default());
        let response = block_on(TestResponse::read(response));
        assert_eq!(response.status.as_u16() as isize, status_code);
        assert_eq!(response.json::<ErrResult>().msg, text);
    }
}

#[test]
fn test_process_result_hides_internal_errors() {
    let t = go_test!("TestProcessResultHidesInternalErrors");
    let refused = Error::new(
        r#"Get "http://localhost:3456/v1/boards": dial tcp 127.0.0.1:3456: connect: connection refused"#,
    );
    for (name, status_code, error, want_msg) in [
        (
            "5xx hides the error",
            500,
            Some(refused),
            "Internal Server Error",
        ),
        (
            "502 hides the error",
            502,
            Some(Error::new("upstream body")),
            "Bad Gateway",
        ),
        (
            "4xx keeps the error",
            400,
            Some(ERR_INVALID_PARAMS),
            "invalid params",
        ),
        ("nil error uses status text", 404, None, "Not Found"),
    ] {
        t.run_async(name, async {
            let c = TestRequest::new(Method::GET, "/api/boards").context();
            let response = process_result(&c, failure(status_code, error), &"SYSOP".into());
            let response = TestResponse::read(response).await;
            assert_eq!(response.status.as_u16() as isize, status_code);
            assert_eq!(response.json::<ErrResult>().msg, want_msg);
        });
    }
}
