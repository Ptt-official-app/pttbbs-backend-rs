//! The values here are the same as in `tools/schema/values_test.go`.

use chrono::NaiveDate;
use chrono_tz::Tz;

use super::go_article_values_test::{read_articles, write_articles};
use super::go_user_values_test::{read_users, write_users};
use super::*;
use crate::bson_m;
use crate::db;
use crate::gocompat::{Bytes, Duration, Time};
use crate::oidc::language::Tag;
use crate::oidc::oidc::{
    AuthRequest, CODE_CHALLENGE_METHOD_S256, GRANT_TYPE_CODE, PROMPT_LOGIN, RESPONSE_MODE_QUERY,
    RESPONSE_TYPE_CODE, SCOPE_OPEN_ID,
};
use crate::oidc::op::{ACCESS_TOKEN_TYPE_JWT, APPLICATION_TYPE_NATIVE};
use crate::pttbbs::bbs::UUserID;
use crate::types::{
    ACCESS_TOKEN_EXPIRE_TS_DURATION, CLIENT_TYPE_APP, CLIENT_TYPE_WEB,
    EXPIRE_OIDC_AUTH_REQUEST_TS_DURATION, NanoTS, REFRESH_TOKEN_EXPIRE_TS_DURATION,
};

const TEXT: &str = "<測試> & \"\\\u{2028}";
const EMAIL: &str = "a+<b>@example.com";
const CLIENT_IP: &str = "127.0.0.1";

/// The values that a writer chooses at random. A reader needs them.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub(super) struct Secrets {
    pub email_token: String,
    pub lock_token: String,
    pub callback_secret: String,
}

/// `setRustConfig`: different lifetimes for the different values.
#[must_use = "the defaults return when this is dropped"]
pub(super) struct Lifetimes;

pub(super) fn set_lifetimes() -> Lifetimes {
    EXPIRE_OIDC_AUTH_REQUEST_TS_DURATION.set(Duration::from_secs(300));
    ACCESS_TOKEN_EXPIRE_TS_DURATION.set(Duration::from_secs(1000));
    REFRESH_TOKEN_EXPIRE_TS_DURATION.set(Duration::from_secs(2000));
    Lifetimes
}

impl Drop for Lifetimes {
    fn drop(&mut self) {
        EXPIRE_OIDC_AUTH_REQUEST_TS_DURATION.reset();
        ACCESS_TOKEN_EXPIRE_TS_DURATION.reset();
        REFRESH_TOKEN_EXPIRE_TS_DURATION.reset();
    }
}

fn strings<T: for<'a> From<&'a str>>(items: &[&str]) -> crate::gocompat::Slice<T> {
    items.iter().map(|item| T::from(item)).collect()
}

fn time(nanoseconds: u32) -> Time {
    let date = NaiveDate::from_ymd_opt(2024, 2, 29).unwrap();
    let local = date.and_hms_nano_opt(12, 34, 56, nanoseconds).unwrap();
    Time::from_local(local, Tz::Asia__Taipei)
}

fn sysop() -> UUserID {
    "SYSOP".into()
}

fn access_token() -> AccessToken {
    AccessToken::new(sysop(), TEXT.into(), NanoTS(1234567890123456789))
}

fn client() -> Client {
    Client {
        client_id: "full".into(),
        client_name: TEXT.into(),
        the_application_type: APPLICATION_TYPE_NATIVE,
        the_access_token_type: ACCESS_TOKEN_TYPE_JWT,
        the_redirect_uris: strings(&["https://example.com/cb"]),
        the_post_logout_redirect_uris: strings(&[]),
        the_response_types: strings(&[RESPONSE_TYPE_CODE]),
        the_grant_types: strings(&[GRANT_TYPE_CODE]),
        client_type: CLIENT_TYPE_APP.into(),
        remote_addr: CLIENT_IP.into(),
        update_nano_ts: NanoTS(1234567890123456789),
    }
}

fn new_client() -> Client {
    let client_type = CLIENT_TYPE_WEB.into();
    Client {
        update_nano_ts: NanoTS(1),
        ..Client::new("new".into(), client_type, Default::default(), String::new())
    }
}

fn oidc_keys() -> [OIDCKey; 2] {
    let key: Vec<u8> = (0..32).collect();
    [("key", Some(Bytes::from(key))), ("no key", None)].map(|(key_id, key)| OIDCKey {
        client_id: "full".into(),
        key_id: key_id.into(),
        key,
    })
}

fn auth_requests() -> [OIDCAuthRequest; 3] {
    let request = AuthRequest {
        client_id: "client".into(),
        redirect_uri: "https://example.com/cb?a=b&c=d".into(),
        state: TEXT.into(),
        nonce: "nonce".into(),
        prompt: strings(&[PROMPT_LOGIN, "unknown"]),
        ui_locales: ["zh-TW", "en"]
            .map(|tag| Tag::parse(tag).unwrap())
            .into_iter()
            .collect(),
        login_hint: "hint".into(),
        max_age: Some(90),
        scopes: strings(&[SCOPE_OPEN_ID]),
        response_type: RESPONSE_TYPE_CODE.into(),
        response_mode: RESPONSE_MODE_QUERY.into(),
        code_challenge: "challenge".into(),
        code_challenge_method: CODE_CHALLENGE_METHOD_S256.into(),
        ..Default::default()
    };
    let full = OIDCAuthRequest {
        id: "full".into(),
        acr: "acr".into(),
        amr: strings(&["pwd"]),
        creation_date: time(789_012_300),
        ..OIDCAuthRequest::new(&request, "")
    };
    let by_username = OIDCAuthRequest {
        id: "username".into(),
        creation_date: time(789_012_300),
        auth_time: time(789_012_300).in_location(Tz::UTC),
        ..OIDCAuthRequest::new_by_username("SYSOP", "client")
    };
    let empty = OIDCAuthRequest {
        id: "empty".into(),
        ..Default::default()
    };
    [full, by_username, empty]
}

fn oidc_access_tokens() -> [OIDCAccessToken; 2] {
    let full = OIDCAccessToken {
        id: "full".into(),
        application_id: "client".into(),
        subject: "SYSOP".into(),
        refresh_token_id: "refresh".into(),
        audience: strings(&["client"]),
        expiration: time(789_012_300),
        scopes: strings(&["openid", TEXT]),
    };
    let empty = OIDCAccessToken {
        id: "empty".into(),
        application_id: "client".into(),
        subject: "SYSOP".into(),
        audience: strings(&[]),
        ..Default::default()
    };
    [full, empty]
}

fn oidc_refresh_tokens() -> [OIDCRefreshToken; 2] {
    let full = OIDCRefreshToken {
        id: "full".into(),
        token: "token".into(),
        auth_time: time(789_012_300),
        amr: strings(&["pwd"]),
        audience: strings(&["client"]),
        subject: "SYSOP".into(),
        application_id: "client".into(),
        expiration: time(0),
        scopes: strings(&["openid"]),
        access_token: "access".into(),
    };
    let empty = OIDCRefreshToken {
        id: "empty".into(),
        ..Default::default()
    };
    [full, empty]
}

/// `writeRustState`: stores one value of every kind.
pub(super) async fn write_state() -> Secrets {
    update_access_token(&access_token()).await.unwrap();
    create_client(&client()).await.unwrap();
    update_client(&new_client()).await.unwrap();
    for key in oidc_keys() {
        let query = bson_m! { OIDC_KEY_KEY_ID_B => key.key_id };
        OIDC_KEY_C.get().create_only(&query, &key).await.unwrap();
    }
    write_articles().await;
    write_users().await;

    set_2fa(&sysop(), "test@example.com", TEXT, Duration::from_secs(10))
        .await
        .unwrap();
    for _ in 0..2 {
        incr_2fa_attempt(&sysop(), Duration::from_secs(20))
            .await
            .unwrap();
    }
    incr_auth_rate_limit(CLIENT_IP, Duration::from_secs(30))
        .await
        .unwrap();
    let email_token = set_email_verification(EMAIL, Duration::from_secs(40))
        .await
        .unwrap();
    let lock_token = try_lock("key", Duration::from_secs(50)).await.unwrap();

    for auth_req in auth_requests() {
        save_auth_request(&auth_req).await.unwrap();
    }
    let callback_secret = set_auth_request_is_auth("full", "SYSOP").await.unwrap();
    save_oidc_code("full", "code").await.unwrap();
    for token in oidc_access_tokens() {
        set_oidc_access_token(&token).await.unwrap();
    }
    for token in oidc_refresh_tokens() {
        set_oidc_refresh_token(&token).await.unwrap();
    }
    Secrets {
        email_token,
        lock_token,
        callback_secret,
    }
}

/// `readRustState`: checks that every value can be read, and uses up the one-time values.
pub(super) async fn read_state(secrets: &Secrets) {
    let query = bson_m! { ACCESS_TOKEN_USER_ID_B => sysop() };
    let got: AccessToken = ACCESS_TOKEN_C.get().find_one(&query, None).await.unwrap();
    assert_eq!(got, access_token());
    for expected in [client(), new_client()] {
        assert_eq!(get_client(&expected.client_id).await.unwrap(), expected);
    }
    for expected in oidc_keys() {
        let got = get_oidc_key(&expected.client_id, &expected.key_id).await;
        assert_eq!(got.unwrap(), expected);
    }
    assert_eq!(update_client(&client()).await, Err(ERR_NO_MATCH));
    read_articles().await;
    read_users().await;

    assert_eq!(get_2fa(&sysop()).await.unwrap().unwrap().token, TEXT);
    let attempts = incr_2fa_attempt(&sysop(), Duration::from_secs(20)).await;
    assert_eq!(attempts, Ok(3));
    let requests = incr_auth_rate_limit(CLIENT_IP, Duration::from_secs(30)).await;
    assert_eq!(requests, Ok(2));
    let email_verification = get_email_verification(&secrets.email_token).await.unwrap();
    assert_eq!(email_verification.email, EMAIL);

    let second = Duration::SECOND;
    unlock("key", "another token").await.unwrap();
    let locked = Err(db::ERR_RDB_ALREADY_EXISTS);
    assert_eq!(try_lock("key", second).await, locked);
    unlock("key", &secrets.lock_token).await.unwrap();
    try_lock("key", second).await.unwrap();

    for expected in auth_requests() {
        let mut got = get_oidc_auth_request_by_request_id(&expected.id)
            .await
            .unwrap();
        assert_eq!(got, expected);
        assert_eq!(got.creation_date.format_rfc3339_nano(), {
            expected.creation_date.format_rfc3339_nano()
        });
        assert_eq!(got.done().await, expected.id == "full");
        if got.is_auth {
            assert_eq!(got.get_subject().await, "SYSOP");
        }
    }
    let [full, ..] = auth_requests();
    let exists = db::ERR_RDB_ALREADY_EXISTS;
    assert_eq!(save_auth_request(&full).await, Err(exists.clone()));
    let again = set_auth_request_is_auth("full", "another user").await;
    assert_eq!(again, Err(exists));
    for expected in [true, false] {
        let is_valid = consume_auth_request_callback_secret("full", &secrets.callback_secret).await;
        assert_eq!(is_valid, Ok(expected));
    }
    assert_eq!(consume_oidc_code("code").await, Ok("full".to_string()));
    assert_eq!(consume_oidc_code("code").await, Err(ERR_NOT_FOUND));

    let tokens = get_oidc_access_tokens_by_subject_and_client_id("SYSOP", "client").await;
    assert_eq!(tokens.unwrap().len(), 2);
    for expected in oidc_access_tokens() {
        let got = get_oidc_access_token(&expected.id).await;
        delete_oidc_access_token(&expected.id).await.unwrap();
        assert_eq!(got, Ok(Some(expected)));
    }
    for expected in oidc_refresh_tokens() {
        let id = expected.id.clone();
        assert_eq!(consume_oidc_refresh_token(&id).await, Ok(expected));
        assert_eq!(get_oidc_refresh_token(&id).await, Err(ERR_NOT_FOUND));
    }
}
