//! Compares small functions with the results that `tools/export-fixtures api` has recorded.

use axum::http::Method;
use serde::Deserialize;

use super::login_register_utils::sprintf_int;
use super::testinit::TestRequest;
use super::*;
use crate::gocompat::Duration;
use crate::testutil::fixture::json as fixture;
use crate::testutil::serial;
use crate::types::NanoTS;

#[derive(Deserialize)]
struct CsrfToken {
    name: String,
    token: String,
    is_valid: bool,
}

#[test]
fn the_same_csrf_tokens_are_valid_as_in_go() {
    let _serial = serial();
    let cases: Vec<CsrfToken> = fixture("api/csrf_tokens.json");
    assert!(cases.iter().filter(|case| case.is_valid).count() > 2);
    assert!(cases.iter().filter(|case| !case.is_valid).count() > 20);
    for case in cases {
        let is_valid = is_valid_csrf_token(&case.token);
        assert_eq!(is_valid, case.is_valid, "{} {}", case.name, case.token);
    }
}

#[derive(Deserialize)]
struct Cookie {
    name: String,
    value: String,
    expire: i64,
    http_only: bool,
    is_remove: bool,
    headers: Vec<String>,
}

#[test]
fn cookies_have_the_attributes_of_go() {
    let _serial = serial();
    let cases: Vec<Cookie> = fixture("api/cookies.json");
    assert!(cases.len() > 40);
    for case in cases {
        let c = TestRequest::new(Method::GET, "/").context();
        if case.is_remove {
            remove_cookie(&c, &case.name, case.http_only);
        } else {
            let expire = Duration(case.expire);
            set_cookie(&c, &case.name, &case.value, expire, case.http_only);
        }
        let response = process_result(&c, Ok(NoParams {}), &Default::default());
        let got = response.headers().get_all("set-cookie").iter();
        let got: Vec<&str> = got.map(|value| value.to_str().unwrap()).collect();
        assert_eq!(got, case.headers, "{:?} {:?}", case.name, case.value);
    }
}

#[test]
fn every_status_code_has_the_text_of_go() {
    let [texts]: [Vec<String>; 1] = fixture("api/status_texts.json");
    assert_eq!(texts.len(), 1000);
    for (status_code, text) in texts.iter().enumerate() {
        assert_eq!(status_text(status_code as isize), text, "{status_code}");
    }
}

#[derive(Deserialize)]
struct Cooldown {
    nano_ts: i64,
    text: String,
}

#[test]
fn a_cooldown_is_shown_in_minutes_and_seconds() {
    let cases: Vec<Cooldown> = fixture("api/cooldowns.json");
    for case in cases {
        let diff_nano_ts = NanoTS(case.nano_ts);
        assert_eq!(err_board_cooldown(diff_nano_ts).to_string(), case.text);
    }
}

#[derive(Deserialize)]
struct Format {
    format: String,
    number: i64,
    text: String,
}

#[test]
fn a_2fa_token_is_formatted_like_go() {
    let cases: Vec<Format> = fixture("api/formats.json");
    for case in cases {
        assert_eq!(
            sprintf_int(&case.format, case.number),
            case.text,
            "{}",
            case.format
        );
    }
}
