use super::testinit::setup_test;
use super::*;
use crate::db::rdb_set;
use crate::go_test;
use crate::gocompat::Duration;
use crate::gocompat::base64::Encoding;
use crate::testutil::block_on;

#[test]
fn test_set_email_verification() {
    let _t = go_test!("TestSetEmailVerification");
    let _state = setup_test();
    let expire = Duration::from_secs(1);
    let email = "test@email.dev";
    block_on(async {
        let got = set_email_verification(email, expire).await.unwrap();
        assert!(!got.ends_with('='), "unexpected = in token: {got}");

        // the token is 32 random bytes, no email hash is appended.
        let token_bytes = Encoding::RawUrl.decode(got.as_bytes()).unwrap();
        assert_eq!(token_bytes.len(), EMAIL_VERIFICATION_TOKEN_LEN);

        let email_verification = get_email_verification(&got).await.unwrap();
        assert_eq!(email_verification.email, email);

        let got2 = set_email_verification(email, expire).await.unwrap();
        assert_ne!(got, got2);

        // Sleep past the TTL: sleeping exactly the TTL races with Redis expiring got2.
        tokio::time::sleep(expire.to_std() + std::time::Duration::from_millis(500)).await;

        assert!(get_email_verification(&got).await.is_err());
        assert!(get_email_verification(&got2).await.is_err());
    });
}

/// Pending tokens issued before the salt and hash were removed can still be read until they
/// expire.
#[test]
fn test_get_email_verification_legacy_format() {
    let _t = go_test!("TestGetEmailVerification_legacyFormat");
    let _state = setup_test();

    // token = random bytes + argon2 hash, value = base64 of {"Email":..,"Salt":..}.
    let legacy_token = "bGVnYWN5LXRva2VuLWFuZC1oYXNoLWxvbmctZW5vdWdo";
    let legacy_value = Encoding::Url.encode(br#"{"Email":"legacy@email.dev","Salt":"c2FsdA=="}"#);
    block_on(async {
        let key = format!("{RDB_PREFIX_EMAIL}{legacy_token}");
        rdb_set(rdb(), &key, &legacy_value, Duration::from_secs(10))
            .await
            .unwrap();

        let got = get_email_verification(legacy_token).await.unwrap();
        assert_eq!(got.email, "legacy@email.dev");
    });
}
