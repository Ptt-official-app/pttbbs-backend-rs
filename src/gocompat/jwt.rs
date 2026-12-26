//! Tokens as golang-jwt writes and checks them.

use chrono::Utc;
use hmac::{Hmac, KeyInit, Mac};
use jsonwebtoken::{Algorithm, DecodingKey, Validation};
use serde_json::Value;
use sha2::Sha256;

use super::GoValue;
use super::base64::Encoding;
use super::error::{Error, Result};
use super::json;

/// `jwt.MapClaims`.
pub type Claims = serde_json::Map<String, Value>;

/// `ParseJwt` of go-pttbbs: `jwt.Parse` with a secret. It accepts every HMAC algorithm, and `exp`
/// and `nbf` are optional.
pub fn parse_hmac(raw: &str, secret: &[u8]) -> Result<Claims> {
    parse_hmac_at(raw, secret, Utc::now().timestamp())
}

fn parse_hmac_at(raw: &str, secret: &[u8], now: i64) -> Result<Claims> {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.algorithms = vec![Algorithm::HS256, Algorithm::HS384, Algorithm::HS512];
    validation.required_spec_claims.clear();
    validation.validate_aud = false;
    // The crate rounds `exp`, and accepts a token in the second in which golang-jwt expires it.
    validation.validate_exp = false;

    let secret = DecodingKey::from_secret(secret).map_err(Error::from_display)?;
    let claims = jsonwebtoken::decode::<Claims>(raw, &secret, &validation)
        .map_err(Error::from_display)?
        .claims;
    if numeric_date(&claims, "exp")?.is_some_and(|expire| now >= expire) {
        return Err(Error::new("token is expired"));
    }
    if numeric_date(&claims, "nbf")?.is_some_and(|start| now < start) {
        return Err(Error::new("token is not valid yet"));
    }
    Ok(claims)
}

/// golang-jwt cuts the dates to whole seconds.
fn numeric_date(claims: &Claims, name: &str) -> Result<Option<i64>> {
    let Some(value) = claims.get(name) else {
        return Ok(None);
    };
    match value.as_f64() {
        Some(seconds) => Ok(Some(seconds as i64)),
        None => Err(Error::from_display(format!("{name} is invalid"))),
    }
}

/// `jwt.NewWithClaims(jwt.SigningMethodHS256, claims).SignedString(secret)`. golang-jwt writes
/// `MapClaims` with sorted keys, so declare the fields of the claims in alphabetical order.
pub fn sign_hs256(claims: &dyn GoValue, secret: &[u8]) -> Result<String> {
    let header = Encoding::RawUrl.encode(br#"{"alg":"HS256","typ":"JWT"}"#);
    let claims = Encoding::RawUrl.encode(&json::to_vec(claims)?);
    let signing_input = format!("{header}.{claims}");

    let mut mac = Hmac::<Sha256>::new_from_slice(secret).expect("HMAC takes a key of any length");
    mac.update(signing_input.as_bytes());
    let signature = Encoding::RawUrl.encode(&mac.finalize().into_bytes());
    Ok(format!("{signing_input}.{signature}"))
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::*;
    use crate::pttbbs::api::EmailJwtClaim;

    #[derive(Deserialize)]
    struct Fixtures {
        tokens: Vec<TokenCase>,
    }

    #[derive(Deserialize)]
    struct TokenCase {
        name: String,
        raw: String,
        now: f64,
        is_valid: bool,
    }

    /// Regenerate the expected values with `tools/export-fixtures gocompat`.
    #[test]
    fn tokens_are_accepted_at_the_same_times_as_in_go() {
        let text = std::fs::read("tests/fixtures/gocompat/cases.json").unwrap();
        let fixtures: Fixtures = serde_json::from_slice(&text).unwrap();
        for case in fixtures.tokens {
            let result = parse_hmac_at(&case.raw, b"secret", case.now as i64);
            assert_eq!(result.is_ok(), case.is_valid, "{}: {result:?}", case.name);
        }
    }

    /// See `docs/differences.md`.
    #[test]
    fn tokens_signed_with_an_empty_secret_are_rejected() {
        let claims = EmailJwtClaim {
            expire: 2000,
            ..Default::default()
        };
        let is_accepted = |secret: &[u8]| {
            let raw = sign_hs256(&claims, secret).unwrap();
            parse_hmac_at(&raw, secret, 1000).is_ok()
        };
        assert!(is_accepted(b"secret"), "the token has not expired");
        assert!(!is_accepted(b""));
    }

    #[test]
    fn tokens_are_the_same_as_in_go() {
        let claims = EmailJwtClaim {
            context: "email".to_string(),
            email: "test@ptt.test".to_string(),
            expire: 1941791805,
            uuser_id: "SYSOP".to_string(),
            ..Default::default()
        };
        // From a comment in the go-pttbbs test TestVerifyEmailJwt.
        assert_eq!(
            sign_hs256(&claims, b"email_jwt_secret").unwrap(),
            "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJjbGkiOiIiLCJjdHgiOiJlbWFpbCIsImVtbCI6InRlc3RAcHR0LnRlc3QiLCJleHAiOjE5NDE3OTE4MDUsInN1YiI6IlNZU09QIn0.u5POkY8IrdzgQuEPnwaZM4gjadXW586c5uYAFmgISns"
        );
    }
}
