use axum::routing::get;

use super::testinit::{TestRequest, setup_test};
use super::*;
use crate::go_test;

#[test]
fn test_index_html_wrapper() {
    let t = go_test!("TestIndexHtmlWrapper");
    let _state = setup_test();
    t.run_async("", async {
        let request = TestRequest::get("/", &NoParams::default());
        let response = request.send("/", get(index_html_wrapper)).await;
        assert_eq!(response.status, 200, "{}", response.body);
        assert_eq!(
            response.body,
            "<document>\n  <body>\n    Hello World\n  </body>\n</document>"
        );
    });
}
