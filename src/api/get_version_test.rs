use std::any::Any;
use std::sync::Arc;

use axum::routing::get;

use super::testinit::{TestRequest, setup_test};
use super::*;
use crate::pttbbs::api as pttbbsapi;
use crate::testutil::block_on;
use crate::types::{GIT_VERSION, VERSION};
use crate::utils::replace_backend;

#[test]
fn the_versions_of_the_backend_and_of_go_pttbbs_are_in_the_answer() {
    let _state = setup_test();
    let _backend = replace_backend(Arc::new(
        |url: &str, _params: &dyn Any, result: &mut dyn Any| {
            assert_eq!(url, "/version");
            let result: &mut Option<pttbbsapi::GetVersionResult> = result.downcast_mut().unwrap();
            *result = Some(pttbbsapi::GetVersionResult {
                version: "1.2.3".to_string(),
                git_version: "abcdef".to_string(),
            });
            (200, Ok(()))
        },
    ));
    VERSION.set("v0.45.5".to_string());
    GIT_VERSION.set("9ca41f3".to_string());
    let request = TestRequest::get(GET_VERSION_R, &NoParams {});
    let response = block_on(request.send(GET_VERSION_R, get(get_version_wrapper)));
    VERSION.reset();
    GIT_VERSION.reset();
    assert_eq!(response.status, 200);
    let answer: GetVersionResult = response.json();
    assert_eq!(answer.version, "v0.45.5");
    assert_eq!(answer.git_version, "9ca41f3");
    assert_eq!(answer.ptt_version, "1.2.3");
    assert_eq!(answer.ptt_git_version, "abcdef");
}
