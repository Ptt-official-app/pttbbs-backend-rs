//! What the tests of the handlers share. `AGENTS.md` has an example.

use std::net::SocketAddr;

use axum::body::{Body, to_bytes};
use axum::extract::ConnectInfo;
use axum::http::{HeaderMap, HeaderName, Method, Request, StatusCode};
use axum::routing::MethodRouter;
use tower::ServiceExt;

use super::{
    BRDNAME_BLACK_LIST_MAP, BRDNAME_WHITE_LIST_MAP, ClientIP, Context, create_csrf_token,
    gen_access_and_refresh_tokens,
};
use crate::configutil::Global;
use crate::gin::route::{Found, Pattern, find};
use crate::gocompat::{GoValue, Slice, json, query};
use crate::oidcop::{self, PROVIDER};
use crate::pttbbs::bbs::Userec;
use crate::schema::{self, Client, UserDetail, update_user_detail};
use crate::testutil::block_on;
use crate::types::{
    ACCESS_TOKEN_NAME, CLIENT_TYPE_APP, CSRF_TOKEN, NanoTS, STATIC_DIR, WEB_CLIENT_ID,
};
use crate::utils::BackendGuard;
use crate::utils::grpc::ClientGuard;
use crate::utils::url::unescape;
use crate::{boardd, db, mand, mockhttp, pttbbs, queue, types, utils};

pub const TEST_IP: &str = "127.0.0.1";
/// The peer of `httptest.NewRequest`.
const TEST_CLIENT_IP: &str = "192.0.2.1";

pub static IS_TEST: Global<bool> = Global::new(|| false);

/// While this is true, every remote address is valid and `set_cookie` does nothing, as in Go.
pub fn is_test() -> bool {
    IS_TEST.get()
}

/// The state between Go's `SetIsTest` and `UnsetIsTest`.
#[must_use = "the test state ends when this is dropped"]
pub struct ApiState {
    original_static_dir: String,
}

/// `SetIsTest`. It does not hold `testutil::serial()`; [`setup_test`] takes everything.
pub fn set_is_test() -> ApiState {
    IS_TEST.set(true);
    ApiState {
        original_static_dir: STATIC_DIR.replace("testcase".into()),
    }
}

impl Drop for ApiState {
    fn drop(&mut self) {
        STATIC_DIR.set(std::mem::take(&mut self.original_static_dir));
        IS_TEST.set(false);
        BRDNAME_WHITE_LIST_MAP.reset();
        BRDNAME_BLACK_LIST_MAP.reset();

        // The mock of go-pttbbs writes the favorites of this user.
        let favorites = std::fs::read("testcase/home2/t/testUser2/.fav.orig").unwrap_or_default();
        let _ = std::fs::write("testcase/home2/t/testUser2/.fav", favorites);
    }
}

/// The state between Go's `setupTest` and `teardownTest`. The fields end in this order.
#[must_use = "the test state ends when this is dropped"]
pub struct TestState {
    _api: ApiState,
    _mand: ClientGuard<dyn mand::ManService>,
    _boardd: ClientGuard<dyn boardd::BoardService>,
    _queue: queue::testinit::TestState,
    _schema: schema::testinit::TestState,
    _utils: BackendGuard,
    _mockhttp: mockhttp::testinit::TestState,
    _db: db::testinit::TestState,
    _types: types::testinit::TestState,
}

/// `setupTest`: the databases are empty but for the client `default_client_id`, and the mocks
/// answer the requests to go-pttbbs, boardd and mand.
pub fn setup_test() -> TestState {
    let types = types::testinit::set_is_test();
    let db = db::testinit::set_is_test();
    let mockhttp = mockhttp::testinit::set_is_test();
    let utils = utils::testinit::set_is_test();
    let schema = schema::testinit::set_is_test();
    let state = TestState {
        _api: set_is_test(),
        _mand: mand::testinit::set_is_test(),
        _boardd: boardd::testinit::set_is_test(),
        _queue: queue::testinit::set_is_test(),
        _schema: schema,
        _utils: utils,
        _mockhttp: mockhttp,
        _db: db,
        _types: types,
    };
    let client_id = "default_client_id".to_string();
    let client_type = CLIENT_TYPE_APP.into();
    let client = Client::new(client_id, client_type, Slice::default(), "localhost".into());
    block_on(schema::create_client(&client)).unwrap();
    state
}

/// The settings while [`enable_all_guest_mode`] is in effect.
#[must_use = "the all-guest mode ends when this is dropped"]
pub struct AllGuestMode(());

/// `enableAllGuestMode`: the board ids are the names of the boards, and only the popular boards
/// can be seen. The caller holds the state of [`setup_test`].
pub fn enable_all_guest_mode() -> AllGuestMode {
    types::IS_ALL_GUEST.set(true);
    pttbbs::types::IS_ALL_GUEST.set(true);
    BRDNAME_WHITE_LIST_MAP.reset();
    BRDNAME_BLACK_LIST_MAP.reset();
    AllGuestMode(())
}

impl Drop for AllGuestMode {
    fn drop(&mut self) {
        types::IS_ALL_GUEST.reset();
        pttbbs::types::IS_ALL_GUEST.reset();
    }
}

/// Ends with the test. It takes the OpenID provider away again.
#[must_use = "the provider ends when this is dropped"]
pub struct TestProvider(());

/// The tokens of the users need it. The caller holds the state of [`setup_test`].
pub fn use_provider() -> TestProvider {
    oidcop::new_provider().unwrap();
    TestProvider(())
}

impl Drop for TestProvider {
    fn drop(&mut self) {
        PROVIDER.reset();
    }
}

/// The access token of a user who logs in with the web client. It needs [`use_provider`], and the
/// user in the db.
pub async fn log_in(username: &str) -> String {
    if schema::get_client(WEB_CLIENT_ID).await.is_err() {
        store_web_client().await;
    }
    let tokens = gen_access_and_refresh_tokens(username, WEB_CLIENT_ID, "");
    tokens.await.unwrap().access_token
}

/// The tokens of the web client need it.
pub async fn store_web_client() {
    let client_type = CLIENT_TYPE_APP.into();
    let client_id = WEB_CLIENT_ID.to_string();
    let client = Client::new(client_id, client_type, Slice::default(), "localhost".into());
    schema::update_client(&client).await.unwrap();
}

/// Stores a user of go-pttbbs, such as `api_var("testUserSYSOP_b")`.
pub async fn deserialize_user_detail_and_update_db_for_test(
    user_b: &Userec,
    update_nano_ts: NanoTS,
) -> UserDetail {
    let user_detail = UserDetail::new(user_b, update_nano_ts);
    update_user_detail(&user_detail).await.unwrap();
    user_detail
}

/// A request of a test. The builder methods take it and give it back.
pub struct TestRequest {
    request: Request<Body>,
}

impl TestRequest {
    /// The peer is that of `httptest.NewRequest`.
    pub fn new(method: Method, target: &str) -> Self {
        let mut request = Request::new(Body::empty());
        *request.method_mut() = method;
        *request.uri_mut() = target.parse().unwrap();
        let client_ip = ClientIP(TEST_CLIENT_IP.to_string());
        request.extensions_mut().insert(client_ip);
        let peer = SocketAddr::new(TEST_CLIENT_IP.parse().unwrap(), 1234);
        request.extensions_mut().insert(ConnectInfo(peer));
        TestRequest { request }
    }

    /// With the params as the query, like `testSetRequest`.
    pub fn get(path: &str, params: &dyn GoValue) -> Self {
        let query = query::encode(&query::values(params));
        TestRequest::new(Method::GET, &format!("{path}?{query}"))
    }

    /// With the params as JSON, like `testSetRequest`.
    pub fn post(path: &str, params: &dyn GoValue) -> Self {
        TestRequest::new(Method::POST, path).body(json::to_vec(params).unwrap())
    }

    pub fn body(mut self, body: impl Into<Body>) -> Self {
        *self.request.body_mut() = body.into();
        self
    }

    /// Adds a header.
    pub fn header(mut self, name: &str, value: &str) -> Self {
        let value = value.parse().unwrap();
        let name: HeaderName = name.parse().unwrap();
        self.request.headers_mut().append(name, value);
        self
    }

    /// Sends what the browser of a user with this access token sends.
    pub fn user(self, access_token: &str) -> Self {
        let csrf_token = create_csrf_token().unwrap();
        self.header(
            "Cookie",
            &format!("{}={access_token}", ACCESS_TOKEN_NAME.get()),
        )
        .header("Cookie", &format!("{}={csrf_token}", CSRF_TOKEN.get()))
        .header("X-CSRFToken", &csrf_token)
    }

    pub fn client_ip(mut self, client_ip: &str) -> Self {
        let client_ip = ClientIP(client_ip.to_string());
        self.request.extensions_mut().insert(client_ip);
        self
    }

    /// The `c` of a test that calls a function instead of a wrapper.
    pub fn context(self) -> Context {
        Context::new(self.request.into_parts().0)
    }

    /// Sends it to a route, which is written as in Go: `/board/:bid` or `/board/*path`.
    pub async fn send(mut self, route: &str, handler: MethodRouter) -> TestResponse {
        let path = unescape(self.request.uri().path()).unwrap();
        let pattern = Pattern::new(route);
        let is_route = find(std::slice::from_ref(&pattern), &path) == Found::Route(0);
        assert!(is_route, "{route} does not match");
        self.request.extensions_mut().insert(pattern.route(&path));
        TestResponse::read(handler.oneshot(self.request).await.unwrap()).await
    }
}

/// `httptest.ResponseRecorder`.
#[derive(Debug, Clone, PartialEq)]
pub struct TestResponse {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: String,
}

impl TestResponse {
    pub async fn read(response: axum::response::Response) -> Self {
        let (parts, body) = response.into_parts();
        let body = to_bytes(body, usize::MAX).await.unwrap();
        TestResponse {
            status: parts.status,
            headers: parts.headers,
            body: String::from_utf8(body.to_vec()).unwrap(),
        }
    }

    /// The first value of a header, or an empty string.
    pub fn header(&self, name: &str) -> &str {
        let value = self.headers.get(name);
        value.map_or("", |value| value.to_str().unwrap())
    }

    pub fn json<T: GoValue + Default>(&self) -> T {
        let mut value = T::default();
        json::from_slice(self.body.as_bytes(), &mut value).unwrap();
        value
    }
}
