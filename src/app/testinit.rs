//! What the tests of the router share.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::body::{Body, to_bytes};
use axum::extract::Request;
use axum::http::HeaderMap;
use mongodb::bson::{Document, doc};
use serde::Deserialize;
use tokio::net::TcpListener;
use tokio::sync::watch;
use tokio::task::JoinHandle;

use crate::api::testinit::IS_TEST;
use crate::api::{self, gen_access_and_refresh_tokens};
use crate::gin::logger::Output;
use crate::gin::server::{Timeouts, serve};
use crate::gin::{Engine, Router};
use crate::gocompat::Slice;
use crate::schema::{Client, UserDetail, update_client, update_user_detail};
use crate::testutil::{block_on, mongo_database, redis_connection, spawn};
use crate::types::{
    ALLOW_ORIGINS, AUTH_RATE_LIMIT_PER_IP, CLIENT_TYPE_APP, EMAIL_SERVER, PRODUCTION, SERVICE_MODE,
    STATIC_DIR, TRUSTED_PROXIES, ZK_PREFIX,
};

/// The peer of `httptest.NewRequest`.
pub const PEER: &str = "192.0.2.1:1234";

/// Resets what the tests change when it is dropped. The caller holds `testutil::serial()`.
pub struct Settings;

impl Drop for Settings {
    fn drop(&mut self) {
        ALLOW_ORIGINS.reset();
        TRUSTED_PROXIES.reset();
        AUTH_RATE_LIMIT_PER_IP.reset();
        EMAIL_SERVER.reset();
        SERVICE_MODE.reset();
        STATIC_DIR.reset();
        ZK_PREFIX.reset();
    }
}

/// The service with the mocks of the Go tests. Unlike in those, cookies are set and remote addresses
/// are checked.
#[must_use = "the test state ends when this is dropped"]
pub struct ServiceState {
    _settings: Settings,
    _api: api::testinit::TestState,
}

pub fn set_up_service() -> ServiceState {
    let api = api::testinit::setup_test();
    block_on(empty_databases());
    IS_TEST.set(false);
    SERVICE_MODE.set(PRODUCTION.into());
    AUTH_RATE_LIMIT_PER_IP.set(1_000_000);
    // Nobody listens there.
    EMAIL_SERVER.set("127.0.0.1:1".into());
    ServiceState {
        _settings: Settings,
        _api: api,
    }
}

impl Drop for ServiceState {
    fn drop(&mut self) {
        block_on(empty_databases());
    }
}

async fn empty_databases() {
    let mongo = mongo_database().await;
    for name in mongo.list_collection_names().await.unwrap() {
        let collection = mongo.collection::<Document>(&name);
        collection.delete_many(doc! {}).await.unwrap();
    }
    let mut redis = redis_connection().await;
    let _: () = redis::cmd("FLUSHDB").query_async(&mut redis).await.unwrap();
}

/// The access token of the user SYSOP, for a client that does not have to send a CSRF token too. It
/// needs the provider, which a router sets.
pub async fn log_in() -> String {
    let user = UserDetail {
        user_id: "SYSOP".into(),
        username: "SYSOP".into(),
        over18: true,
        ..UserDetail::default()
    };
    update_user_detail(&user).await.unwrap();
    let client_id = "test-app";
    let client_type = CLIENT_TYPE_APP.into();
    let remote_addr = "localhost".to_string();
    let client = Client::new(client_id.into(), client_type, Slice::default(), remote_addr);
    update_client(&client).await.unwrap();
    let tokens = gen_access_and_refresh_tokens("SYSOP", client_id, "");
    tokens.await.unwrap().access_token
}

/// The lines of the access log.
#[derive(Clone, Default)]
pub struct AccessLog(Arc<Mutex<String>>);

impl AccessLog {
    pub fn output(&self) -> Output {
        let log = self.0.clone();
        Box::new(move |line| log.lock().unwrap().push_str(line))
    }

    pub fn take(&self) -> String {
        std::mem::take(&mut self.0.lock().unwrap())
    }
}

/// `httptest.NewServer`. It stops when it is dropped.
pub struct Server {
    pub address: String,
    running: watch::Sender<bool>,
}

impl Server {
    pub fn start(engine: Engine) -> Self {
        let read = Duration::from_secs(180);
        let shutdown = Duration::from_secs(5);
        Server::start_with(engine, Timeouts { read, shutdown }).0
    }

    /// Also returns the task that ends when the server has stopped.
    pub fn start_with(engine: Engine, timeouts: Timeouts) -> (Self, JoinHandle<()>) {
        let listener = block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let router = Router::from(engine);
        let (running, shutdown) = watch::channel(false);
        let task = spawn(serve(listener, router, timeouts, shutdown));
        let server = Server { address, running };
        (server, task)
    }

    pub fn stop(&self) {
        self.running.send_replace(true);
    }
}

pub fn list(values: &[&str]) -> Slice<String> {
    values.iter().map(|value| value.to_string()).collect()
}

/// What Go has answered. The headers of the connection are left out, the names are in lower case,
/// and they are sorted.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Answer {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

impl Answer {
    pub fn header(&self, name: &str) -> &str {
        let mut headers = self.headers.iter();
        let found = headers.find(|(each, _)| each == name);
        found.map_or("", |(_, value)| value)
    }
}

pub fn request(method: &str, target: &str, headers: &[(&str, &str)]) -> Request {
    let request = Request::builder().method(method).uri(target);
    let request = headers.iter().fold(request, |request, (name, value)| {
        request.header(*name, value.as_bytes())
    });
    let request = request.body(Body::empty());
    request.unwrap_or_else(|e| panic!("{method} {target}: {e}"))
}

/// `httptest.ResponseRecorder`.
pub async fn answer(engine: &Arc<Engine>, peer: &str, request: Request) -> Answer {
    let peer: SocketAddr = peer.parse().unwrap();
    let response = engine.clone().answer(peer, request).await;
    let (parts, body) = response.into_parts();
    let body = to_bytes(body, usize::MAX).await.unwrap();
    Answer {
        status: parts.status.as_u16(),
        headers: headers(&parts.headers),
        body: String::from_utf8(body.to_vec()).unwrap(),
    }
}

fn headers(headers: &HeaderMap) -> Vec<(String, String)> {
    let headers = headers.iter().map(|(name, value)| {
        let value = String::from_utf8_lossy(value.as_bytes()).into_owned();
        (name.to_string(), value)
    });
    let mut headers: Vec<_> = headers.collect();
    headers.sort_by(|a, b| a.0.cmp(&b.0));
    headers
}
