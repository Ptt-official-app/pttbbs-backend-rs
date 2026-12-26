//! Sends the requests of `tests/fixtures/oidc` and expects the answers and the calls to the
//! storage that `tools/oidc` recorded. The clock and the random numbers are those of the
//! recording, so every byte has to be the same.

use std::collections::BTreeMap;

use axum::body::{Body, to_bytes};
use axum::http::{HeaderName, HeaderValue, Method, Request};
use serde_json::Value;

use super::storage_test::{TestEnvironment, TestStorage, text, unhex};
use super::{Config, Provider};
use crate::gocompat::time::Time;
use crate::testutil::block_on;

pub fn config(issuer: &str, allow_insecure: bool, logout_url: &str) -> Config {
    use sha2::{Digest, Sha256};
    Config {
        issuer: issuer.to_string(),
        allow_insecure,
        crypto_key: Sha256::digest(b"test-only-op-key").into(),
        crypto_key_id: "test-only-op-key-id".to_string(),
        default_logout_redirect_uri: logout_url.to_string(),
    }
}

pub fn read_fixture(name: &str) -> Value {
    let path = format!("tests/fixtures/oidc/{name}.json");
    serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap()
}

pub fn items(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn text_map(value: &Value) -> BTreeMap<String, String> {
    let entries = value.as_object().into_iter().flatten();
    entries
        .map(|(key, value)| (key.clone(), text(value).to_string()))
        .collect()
}

pub fn request(recorded: &Value) -> Request<Body> {
    let mut body = text(&recorded["body"]).as_bytes().to_vec();
    let padding = recorded["padding"].as_u64().unwrap_or(0);
    body.extend(std::iter::repeat_n(b'a', usize::try_from(padding).unwrap()));
    let mut request = Request::builder()
        .method(Method::from_bytes(text(&recorded["method"]).as_bytes()).unwrap())
        .uri(text(&recorded["target"]))
        .body(Body::from(body))
        .unwrap();
    for header in items(&recorded["headers"]) {
        request.headers_mut().append(
            text(&header[0]).parse::<HeaderName>().unwrap(),
            // The HTTP server drops the blanks around a value.
            HeaderValue::from_bytes(text(&header[1]).as_bytes().trim_ascii()).unwrap(),
        );
    }
    request
}

type Answer = (u64, Vec<(String, String)>, String);

fn expected_answer(recorded: &Value) -> Answer {
    let headers = items(&recorded["headers"]).iter();
    let headers = headers.map(|header| {
        let name = text(&header[0]).to_ascii_lowercase();
        (name, text(&header[1]).to_string())
    });
    (
        recorded["status"].as_u64().unwrap(),
        headers.collect(),
        text(&recorded["body"]).to_string(),
    )
}

fn actual_answer(provider: &Provider<TestStorage, TestEnvironment>, recorded: &Value) -> Answer {
    let is_head = recorded["method"] == "HEAD";
    let response = block_on(provider.handle(request(recorded)));
    let (parts, body) = response.into_parts();
    let body = block_on(to_bytes(body, usize::MAX)).unwrap();
    let mut headers: Vec<(String, String)> = parts
        .headers
        .iter()
        .map(|(name, value)| {
            let value = String::from_utf8(value.as_bytes().to_vec()).unwrap();
            (name.to_string(), value)
        })
        .collect();
    // Stable, so the values of one header keep their order.
    headers.sort_by(|a, b| a.0.cmp(&b.0));
    // The HTTP server drops the body of an answer to HEAD.
    let body = if is_head { Vec::new() } else { body.to_vec() };
    (
        parts.status.as_u16().into(),
        headers,
        String::from_utf8(body).unwrap(),
    )
}

fn replay(name: &str, expected_steps: usize) {
    let fixture = read_fixture(name);
    let mut steps = 0;
    let mut failures = Vec::new();
    for scenario in items(&fixture["scenarios"]) {
        let environment = TestEnvironment::default();
        let recorded = &scenario["config"];
        let config = config(
            text(&recorded["issuer"]),
            recorded["allow_insecure"].as_bool().unwrap(),
            text(&recorded["logout_url"]),
        );
        let storage = TestStorage::new(environment.clone());
        let provider = Provider::with_environment(config, storage, environment.clone()).unwrap();
        for step in items(&scenario["steps"]) {
            steps += 1;
            let now = step["now"].as_i64().unwrap();
            environment.set(Time::from_unix(0, now), unhex(text(&step["random"])));
            if let Some(id) = step["login"].as_str() {
                provider.storage().log_in(id);
            }
            for (code, id) in text_map(&step["codes"]) {
                provider.storage().add_code(&code, &id);
            }
            provider.storage().set_failures(text_map(&step["failures"]));

            let expected = expected_answer(&step["response"]);
            let actual = actual_answer(&provider, &step["request"]);
            let calls = provider.storage().take_calls();
            if actual != expected || calls != items(&step["calls"]) {
                failures.push(format!(
                    "{} / {}\n  {}\n  Go   {expected:?}\n  Rust {actual:?}\n  Go   {}\n  Rust {}",
                    text(&scenario["name"]),
                    text(&step["name"]),
                    step["request"],
                    step["calls"],
                    Value::Array(calls),
                ));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {steps} steps differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
    assert_eq!(steps, expected_steps);
}

#[test]
fn authorization_requests_are_answered_like_go() {
    replay("authorize", 468);
}

#[test]
fn token_requests_are_answered_like_go() {
    replay("token", 516);
}

#[test]
fn userinfo_revoke_and_end_session_are_answered_like_go() {
    replay("session", 551);
}

#[test]
fn every_route_and_origin_is_answered_like_go() {
    replay("routes", 217);
}

#[test]
fn issuers_are_checked_like_go() {
    let fixture = read_fixture("issuers");
    let issuers = items(&fixture["issuers"]);
    assert_eq!(issuers.len(), 68);
    for case in issuers {
        let environment = TestEnvironment::default();
        let provider = Provider::with_environment(
            config(
                text(&case["issuer"]),
                case["allow_insecure"].as_bool().unwrap(),
                "",
            ),
            TestStorage::new(environment.clone()),
            environment,
        );
        let error = provider.err().map(|error| error.to_string());
        assert_eq!(error.as_deref(), case["error"].as_str(), "{case}");
    }
}

#[test]
fn callback_urls_are_built_like_go() {
    let environment = TestEnvironment::default();
    let storage = TestStorage::new(environment.clone());
    let config = config("https://op.test", false, "");
    let provider = Provider::with_environment(config, storage, environment).unwrap();
    for (id, url) in text_map(&read_fixture("issuers")["callback_urls"]) {
        assert_eq!(provider.auth_callback_url(&id), url);
    }
}
