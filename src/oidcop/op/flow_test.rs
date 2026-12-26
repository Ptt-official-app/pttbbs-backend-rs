//! A user of the provider from the login to the logout, with the real clock and random numbers.
//! `tools/export-fixtures oidc-verify` lets the Go version use what one of these logins returned.

use std::path::Path;

use axum::body::{Body, to_bytes};
use axum::http::header::{AUTHORIZATION, CONTENT_TYPE, LOCATION};
use axum::http::{Request, StatusCode};
use serde_json::{Value, json};

use super::environment::{Environment, SystemEnvironment};
use super::provider::*;
use super::replay_test::config;
use super::storage_test::{TestEnvironment, TestStorage, USER, text};
use crate::gocompat::binding::{Values, parse_query};
use crate::gocompat::query;
use crate::oidc::oidc::new_sha_code_challenge;
use crate::testutil::block_on;

const VERIFIER: &str = "test-only-code-verifier-0123456789-abcdefghijk";
const WEB_REDIRECT_URI: &str = "https://web.test/cb";
const SERVER_REDIRECT_URI: &str = "https://server.test/cb";
const INTEROP_FILE: &str = "target/oidc-interop/rust.json";

struct Session {
    provider: Provider<TestStorage>,
}

type Params<'a> = &'a [(&'a str, &'a str)];

fn encode(params: Params) -> String {
    let mut values = Values::default();
    for (name, value) in params {
        let items = values.entry(name.to_string()).or_default();
        items.push(value.to_string());
    }
    query::encode(&values)
}

impl Session {
    fn new() -> Self {
        let environment = TestEnvironment::default();
        environment.set(SystemEnvironment.now(), Vec::new());
        let storage = TestStorage::new(environment);
        let config = config("https://op.test", false, "http://localhost:5173");
        Session {
            provider: Provider::new(config, storage).unwrap(),
        }
    }

    fn send(&self, request: Request<Body>) -> (StatusCode, String, String) {
        let response = block_on(self.provider.handle(request));
        let status = response.status();
        let location = response.headers().get(LOCATION);
        let location = location.map_or("", |value| value.to_str().unwrap());
        let location = location.to_string();
        let body = block_on(to_bytes(response.into_body(), usize::MAX)).unwrap();
        (status, location, String::from_utf8(body.to_vec()).unwrap())
    }

    fn get(&self, target: &str) -> (StatusCode, String, String) {
        self.send(Request::get(target).body(Body::empty()).unwrap())
    }

    fn post(&self, path: &str, params: Params) -> (StatusCode, String) {
        let request = Request::post(path)
            .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(Body::from(encode(params)))
            .unwrap();
        let (status, _, body) = self.send(request);
        (status, body)
    }

    fn token(&self, params: Params) -> Value {
        let (status, body) = self.post(TOKEN_PATH, params);
        assert_eq!(status, StatusCode::OK, "{body}");
        serde_json::from_str(&body).unwrap()
    }

    fn user(&self, access_token: &str) -> (StatusCode, String) {
        let request = Request::get(USERINFO_PATH)
            .header(AUTHORIZATION, format!("Bearer {access_token}"))
            .body(Body::empty())
            .unwrap();
        let (status, _, body) = self.send(request);
        (status, body)
    }

    /// Returns the ID of the auth request and the code that the client gets.
    fn log_in(&self, client_id: &str, redirect_uri: &str) -> (String, String) {
        let params = encode(&[
            ("client_id", client_id),
            ("redirect_uri", redirect_uri),
            ("response_type", "code"),
            ("scope", "openid profile offline_access"),
            ("state", "a b"),
            ("nonce", "n0nce"),
            ("code_challenge", &new_sha_code_challenge(VERIFIER)),
            ("code_challenge_method", "S256"),
        ]);
        let (status, login_page, _) = self.get(&format!("{AUTH_PATH}?{params}"));
        assert_eq!(status, StatusCode::FOUND);
        let (_, id) = login_page.split_once("authRequestID=").unwrap();

        self.provider.storage().log_in(id);
        let callback = self.provider.auth_callback_url(id);
        let (status, location, _) = self.get(callback.strip_prefix("https://op.test").unwrap());
        assert_eq!(status, StatusCode::FOUND);
        let (target, params) = location.split_once('?').unwrap();
        assert_eq!(target, redirect_uri);
        let (params, _) = parse_query(params.as_bytes());
        assert_eq!(params["state"], ["a b"]);
        (id.to_string(), params["code"][0].clone())
    }

    fn exchange(&self, client_id: &str, redirect_uri: &str, code: &str) -> Value {
        self.token(&[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect_uri),
            ("client_id", client_id),
            ("code_verifier", VERIFIER),
        ])
    }
}

#[test]
fn a_user_logs_in_reads_the_profile_refreshes_and_logs_out() {
    let session = Session::new();
    let (_, code) = session.log_in("web", WEB_REDIRECT_URI);
    let tokens = session.exchange("web", WEB_REDIRECT_URI, &code);
    let access = text(&tokens["access_token"]);

    let (status, body) = session.user(access);
    assert_eq!(status, StatusCode::OK);
    let profile: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(profile["sub"], USER);

    let (status, body) = session.post(
        TOKEN_PATH,
        &[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("redirect_uri", WEB_REDIRECT_URI),
            ("client_id", "web"),
            ("code_verifier", VERIFIER),
        ],
    );
    assert_eq!(status, StatusCode::BAD_REQUEST, "a code works once: {body}");

    let refresh = |refresh_token: &str| {
        session.token(&[
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
            ("client_id", "web"),
        ])
    };
    let refreshed = refresh(text(&tokens["refresh_token"]));
    let new_access = text(&refreshed["access_token"]);
    assert_eq!(session.user(new_access).0, StatusCode::OK);
    assert_eq!(session.user(access).0, StatusCode::FORBIDDEN);

    let params = encode(&[
        ("client_id", "web"),
        ("post_logout_redirect_uri", "https://web.test/bye"),
        ("state", "x"),
    ]);
    let (status, location, _) = session.get(&format!("{END_SESSION_PATH}?{params}"));
    assert_eq!(status, StatusCode::FOUND);
    assert_eq!(location, "https://web.test/bye?state=x");

    let revoked = refresh(text(&refreshed["refresh_token"]));
    let (status, body) = session.post(
        REVOCATION_PATH,
        &[
            ("token", text(&revoked["refresh_token"])),
            ("client_id", "web"),
        ],
    );
    assert_eq!((status, body.as_str()), (StatusCode::OK, ""));
    let access = text(&revoked["access_token"]);
    assert_eq!(session.user(access).0, StatusCode::FORBIDDEN);
}

#[test]
fn no_two_codes_are_the_same() {
    let session = Session::new();
    let crypto = &session.provider.crypto;
    let codes: std::collections::HashSet<String> = (0..100)
        .map(|_| crypto.encrypt(&SystemEnvironment, "request-1"))
        .collect();
    assert_eq!(codes.len(), 100);
}

/// Every value comes from the endpoints. The Go version checks them in `tools/oidc/verify_test.go`.
#[test]
fn a_login_is_written_down_for_the_go_version() {
    let session = Session::new();
    let (unused_id, unused_code) = session.log_in("web", WEB_REDIRECT_URI);
    let (_, code) = session.log_in("web", WEB_REDIRECT_URI);
    let web = session.exchange("web", WEB_REDIRECT_URI, &code);
    let (_, code) = session.log_in("server", SERVER_REDIRECT_URI);
    let server = session.exchange("server", SERVER_REDIRECT_URI, &code);
    let keys: Value = serde_json::from_str(&session.get(KEYS_PATH).2).unwrap();

    let login = json!({
        "auth_request_id": unused_id,
        "code": unused_code,
        "web": web,
        "server": server,
        "server_code": code,
        "keys": keys,
    });
    let file = Path::new(INTEROP_FILE);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, serde_json::to_vec_pretty(&login).unwrap()).unwrap();
}
