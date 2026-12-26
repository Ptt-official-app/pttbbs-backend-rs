use axum::http::Method;
use axum::routing::get;

use super::testinit::{
    TestRequest, TestResponse, deserialize_user_detail_and_update_db_for_test, log_in, setup_test,
    use_provider,
};
use super::*;
use crate::testutil::block_on;
use crate::testutil::fixture::api_var;
use crate::testutil::http_server::HttpServer;
use crate::types::{NanoTS, ZK_PREFIX};
use crate::zk::{ZkProxy, new_zk_proxy};

struct Upstream {
    server: HttpServer,
    proxy: std::sync::Arc<ZkProxy>,
}

impl Upstream {
    fn start() -> Self {
        let server = HttpServer::answering(200, "a challenge");
        ZK_PREFIX.set(server.url.clone());
        let proxy = new_zk_proxy().into();
        Upstream { server, proxy }
    }

    async fn get(&self, request: TestRequest) -> TestResponse {
        let proxy = self.proxy.clone();
        let wrapper = get(async move |request: ApiRequest| zk_proxy_wrapper(&proxy, request).await);
        request.send(ZK_GET_CHALLENGE_R, wrapper).await
    }
}

impl Drop for Upstream {
    fn drop(&mut self) {
        ZK_PREFIX.reset();
    }
}

#[test]
fn the_zk_proxy_is_only_for_users_who_are_logged_in() {
    let _state = setup_test();
    let _provider = use_provider();
    let upstream = Upstream::start();
    block_on(async {
        let request = || TestRequest::new(Method::GET, "/challenge/1");
        let guest = upstream.get(request()).await;
        assert_eq!(guest.status, 401);
        assert_eq!(guest.body, r#"{"Msg":"invalid user","tokenuser":""}"#);
        let invalid = upstream.get(request().user("x")).await;
        assert_eq!(invalid.status, 401);
        assert!(upstream.server.received().is_empty());

        let user = api_var("testUserSYSOP_b");
        deserialize_user_detail_and_update_db_for_test(&user, NanoTS(123456890000000000)).await;
        let access_token = log_in("SYSOP").await;
        let user = upstream.get(request().user(&access_token)).await;
        assert_eq!((user.status.as_u16(), &*user.body), (200, "a challenge"));
        let received = upstream.server.received_one();
        assert_eq!(received.target, "/challenge/1");
        assert_eq!(received.header("x-forwarded-for"), "192.0.2.1");
        assert_eq!(received.header("cookie"), "");
    });
}
