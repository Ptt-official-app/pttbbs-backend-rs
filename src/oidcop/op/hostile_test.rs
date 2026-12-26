//! Large, deeply nested and malformed requests.

use std::time::{Duration, Instant};

use axum::body::{Body, Bytes};
use axum::http::header::{
    ACCESS_CONTROL_REQUEST_HEADERS, ACCESS_CONTROL_REQUEST_METHOD, AUTHORIZATION, CONTENT_TYPE,
    ORIGIN,
};
use axum::http::request::Builder;
use axum::http::{HeaderValue, Method, Request, StatusCode, Uri};
use serde_json::Value;

use super::provider::*;
use super::replay_test::{config, items, read_fixture, request};
use super::storage_test::{TestEnvironment, TestStorage, text};
use crate::gocompat::base64::Encoding;
use crate::testutil::block_on;

/// Anything that is linear in the size of the request takes a fraction of this, and anything
/// quadratic takes hours.
const TIME_LIMIT: Duration = Duration::from_secs(20);
const LARGE: usize = 1 << 20;
/// More than this does not fit into the header that the HTTP server accepts.
const LARGE_HEADER: usize = 1 << 18;

const FORM: &str = "application/x-www-form-urlencoded";

fn provider() -> Provider<TestStorage> {
    let storage = TestStorage::new(TestEnvironment::default());
    Provider::new(config("https://op.test", false, "https://op.test"), storage).unwrap()
}

fn segment(text: &str) -> String {
    Encoding::RawUrl.encode(text.as_bytes())
}

fn post(path: &str, content_type: &str, body: impl Into<Bytes>) -> Request<Body> {
    let builder = Request::post(path).header(CONTENT_TYPE, content_type);
    builder.body(Body::from(body.into())).unwrap()
}

fn with_token(token: &str) -> Request<Body> {
    post(USERINFO_PATH, FORM, format!("access_token={token}"))
}

fn without_body(builder: Builder) -> Request<Body> {
    builder.body(Body::empty()).unwrap()
}

#[track_caller]
fn assert_rejected_in_time(name: &str, request: Request<Body>) {
    let provider = provider();
    let start = Instant::now();
    let status = block_on(provider.handle(request)).status();
    let elapsed = start.elapsed();
    assert!(elapsed < TIME_LIMIT, "{name} took {elapsed:?}");
    assert_ne!(status, StatusCode::OK, "{name}");
}

#[test]
fn deep_json_does_not_overflow_the_stack() {
    for (open, close) in [("[", "]"), (r#"{"a":"#, "}")] {
        let nested = format!("{}1{}", open.repeat(LARGE / 8), close.repeat(LARGE / 8));
        let header = segment(r#"{"alg":"EdDSA","kid":"key_id"}"#);
        let payload = segment(&format!(r#"{{"iss":"https://op.test","a":{nested}}}"#));
        let nested_header = segment(&format!(r#"{{"alg":"EdDSA","a":{nested}}}"#));
        for token in [
            format!("{header}.{payload}.AA"),
            format!("{nested_header}.{payload}.AA"),
            format!("{nested_header}.AA.AA.AA.AA"),
        ] {
            assert_rejected_in_time("access token", with_token(&token));
            let grant = "grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Ajwt-bearer";
            let assertion = format!("{grant}&assertion={token}");
            assert_rejected_in_time("assertion", post(TOKEN_PATH, FORM, assertion));
            assert_rejected_in_time(
                "request object",
                post(AUTH_PATH, FORM, format!("request={token}")),
            );
        }
    }
}

#[test]
fn large_tokens_take_linear_time() {
    let members: String = (0..LARGE / 16).map(|i| format!(r#","{i}":{i}"#)).collect();
    let header = segment(&format!(r#"{{"alg":"EdDSA"{members}}}"#));
    let repeated = segment(&format!("{{{}\"alg\":1}}", r#""a":1,"#.repeat(LARGE / 8)));
    let payload = segment(&format!(r#"{{"iss":"https://op.test"{members}}}"#));
    let quotes = segment(&format!(r#"{{"a":"{}"#, "\\\"".repeat(LARGE / 2)));
    for (name, token) in [
        ("members", format!("{header}.{payload}.AA")),
        ("repeated members", format!("{repeated}.{payload}.AA")),
        ("quotes", format!("{quotes}.{quotes}.AA")),
        ("dots", ".".repeat(LARGE)),
        ("line breaks", "%0A".repeat(LARGE)),
        ("CFB", "A".repeat(LARGE)),
    ] {
        assert_rejected_in_time(name, with_token(&token));
    }
}

#[test]
fn large_forms_take_linear_time() {
    for (name, body) in [
        ("separators", "&".repeat(LARGE)),
        ("one name", "a=1&".repeat(LARGE / 4)),
        (
            "many names",
            (0..LARGE / 8).map(|i| format!("{i}=&")).collect(),
        ),
        ("escapes", "%41".repeat(LARGE / 3)),
        ("malformed escapes", "%&".repeat(LARGE / 2)),
        ("scopes", format!("scope={}", "+".repeat(LARGE))),
        ("prompts", format!("prompt={}", "none+".repeat(LARGE / 5))),
        ("locales", format!("ui_locales={}", "en+".repeat(LARGE / 3))),
        (
            "one locale",
            format!("ui_locales=en{}", "-a".repeat(LARGE / 2)),
        ),
    ] {
        for path in [AUTH_PATH, TOKEN_PATH, REVOCATION_PATH] {
            assert_rejected_in_time(name, post(path, FORM, body.clone()));
        }
    }
}

#[test]
fn large_multipart_bodies_take_linear_time() {
    const HEADER: &str = "--x\r\nContent-Disposition: form-data; name=\"a\"";
    for (name, body) in [
        ("almost boundaries", "\r\n--".repeat(LARGE / 4)),
        ("line breaks", "\r\n".repeat(LARGE)),
        ("parts", format!("{HEADER}\r\n\r\n1\r\n").repeat(LARGE / 64)),
        (
            "almost boundaries in a part",
            format!("{HEADER}\r\n\r\n{}", "\r\n--xy".repeat(LARGE / 6)),
        ),
        (
            "headers",
            format!("--x\r\n{}", "a: b\r\n".repeat(LARGE / 6)),
        ),
        (
            "folded header",
            format!("--x\r\na: b{}", "\r\n b".repeat(LARGE / 4)),
        ),
        (
            "parameters",
            format!("{HEADER}{}\r\n\r\n", "; b=c".repeat(LARGE / 5)),
        ),
        (
            "quoted-printable",
            format!(
                "{HEADER}\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\n{}\r\n--x--",
                "= \n".repeat(LARGE / 3)
            ),
        ),
    ] {
        let request = post(USERINFO_PATH, "multipart/form-data; boundary=x", body);
        assert_rejected_in_time(name, request);
    }
}

#[test]
fn large_headers_take_linear_time() {
    for (name, content_type) in [
        (
            "parameters",
            format!("{FORM}{}", ";a=b".repeat(LARGE_HEADER / 4)),
        ),
        ("blanks", format!("{FORM};{}x", " ".repeat(LARGE_HEADER))),
        (
            "quotes",
            format!("{FORM};a=\"{}", "\\\"".repeat(LARGE_HEADER / 2)),
        ),
    ] {
        assert_rejected_in_time(name, post(TOKEN_PATH, &content_type, "a=b"));
    }
    let credentials = Encoding::Std.encode(":".repeat(LARGE_HEADER).as_bytes());
    let request = Request::post(TOKEN_PATH).header(AUTHORIZATION, format!("Basic {credentials}"));
    assert_rejected_in_time("credentials", without_body(request));
    for names in [",", ", ", "accept,", " \t"] {
        let request = Request::options(TOKEN_PATH)
            .header(ORIGIN, "https://web.test")
            .header(ACCESS_CONTROL_REQUEST_METHOD, "POST")
            .header(
                ACCESS_CONTROL_REQUEST_HEADERS,
                format!("{}x", names.repeat(LARGE_HEADER / 8)),
            );
        assert_rejected_in_time("preflight", without_body(request));
    }
}

/// `xorshift64*`: the same damage in every run.
struct Noise(u64);

impl Noise {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as usize % limit
    }

    fn damage(&mut self, text: &[u8]) -> Vec<u8> {
        const LIKELY: &[u8] = b"%=&.;:\"{}[]\\/?#@+,-_* \r\n\0\x7f\xff\xc3A0";
        let mut text = text.to_vec();
        for _ in 0..=self.below(3) {
            let at = self.below(text.len() + 1);
            let c = LIKELY[self.below(LIKELY.len())];
            match self.below(4) {
                0 => text.insert(at, c),
                1 if at < text.len() => text[at] = c,
                2 if at < text.len() => drop(text.remove(at)),
                _ => text.truncate(at),
            }
        }
        text
    }
}

fn damaged(noise: &mut Noise, recorded: &Value) -> Request<Body> {
    let mut request = request(recorded);
    let target = noise.damage(text(&recorded["target"]).as_bytes());
    if noise.below(2) == 0
        && let Ok(target) = Uri::try_from(target)
    {
        *request.uri_mut() = target;
    }
    for value in request.headers_mut().values_mut() {
        let changed = HeaderValue::from_bytes(&noise.damage(value.as_bytes()));
        if noise.below(2) == 0
            && let Ok(changed) = changed
        {
            *value = changed;
        }
    }
    if noise.below(2) == 0 {
        *request.body_mut() = Body::from(noise.damage(text(&recorded["body"]).as_bytes()));
    }
    if noise.below(8) == 0 {
        *request.method_mut() = Method::POST;
    }
    request
}

/// Damages the recorded requests. A panic of the provider fails the test.
#[test]
fn damaged_requests_are_answered() {
    let mut noise = Noise(1);
    for name in ["authorize", "token", "session", "routes"] {
        let fixture = read_fixture(name);
        let provider = provider();
        for scenario in items(&fixture["scenarios"]) {
            for step in items(&scenario["steps"]) {
                for _ in 0..10 {
                    let request = damaged(&mut noise, &step["request"]);
                    let status = block_on(provider.handle(request)).status();
                    assert!(status.as_u16() < 600);
                }
            }
        }
    }
}
