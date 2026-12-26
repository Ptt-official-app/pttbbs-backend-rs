//! Tokens that a client signs: assertions (`private_key_jwt` and the JWT bearer grant) and request
//! objects.
//!
//! None can be valid. The backend stores Ed25519 keys for its clients, while the verifiers of
//! zitadel only allow RS256, ES256 and PS256. What is left to port are the errors.

use super::environment::Environment;
use super::jws::{self, Jws, ParseError};
use super::provider::Provider;
use super::storage::{Storage, StorageError};
use crate::gocompat;
use crate::gocompat::gostring::decode_utf8;
use crate::gocompat::json::{self, JsonError};
use crate::gocompat::strconv::parse_float;
use crate::gocompat::time::{Duration, Time};
use crate::oidc::oidc::claims::{Alias, RequestObject};
use crate::oidc::oidc::{AuthRequest, Error, ErrorType, new_error};

pub const JWT_ASSERTION: &str = "urn:ietf:params:oauth:client-assertion-type:jwt-bearer";

const ALGORITHMS: [&str; 3] = ["RS256", "ES256", "PS256"];

const OFFSET: Duration = Duration::SECOND;
const MAX_AGE: Duration = Duration(3600 * Duration::SECOND.0);

impl<S: Storage, E: Environment> Provider<S, E> {
    /// `op.VerifyJWTAssertion`.
    pub(super) async fn verify_assertion(&self, assertion: &str) -> Error {
        let claims = match parse_claims(assertion) {
            Ok(claims) => claims,
            Err(error) => return error,
        };
        if !claims.audience.0.contains(&self.issuer) {
            return invalid_grant(format!(
                "audience is not valid: Audience must contain client_id \"{}\"",
                self.issuer
            ));
        }
        if let Err(error) = check_times(&claims, self.environment.now()) {
            return invalid_grant(error);
        }
        if claims.issuer != claims.subject {
            return invalid_grant("delegation not allowed, issuer and sub must be identical");
        }
        match self.signature_error(assertion, &claims.issuer).await {
            SignatureError::Malformed => new_error(ErrorType::InvalidRequest)
                .with_description(SignatureError::Malformed.to_string()),
            error => invalid_grant(error.to_string()),
        }
    }

    /// `op.ParseRequestObject`.
    pub(super) async fn verify_request_object(&self, request: &AuthRequest) -> StorageError {
        let token = &request.request_param;
        let object = match jws::unverified_payload(token) {
            Err(error) => {
                let error = format!("parsing of request failed: {error}");
                return gocompat::Error::from_display(error).into();
            }
            Ok(payload) => match RequestObject::from_json(&payload) {
                Ok(object) => object,
                Err(error) => return gocompat::Error::from_display(error).into(),
            },
        };
        let invalid_request = new_error(ErrorType::InvalidRequest);
        let description = if !object.client_id.is_empty() && object.client_id != request.client_id {
            "missing or wrong client id in request"
        } else if !object.response_type.0.is_empty()
            && object.response_type != request.response_type
        {
            "missing or wrong response type in request"
        } else if object.issuer != object.client_id {
            "missing or wrong issuer in request"
        } else if !object.audience.0.contains(&self.issuer) {
            "issuer missing in audience"
        } else {
            let error = self.signature_error(token, &object.issuer).await;
            return invalid_request
                .with_description("invalid request signature")
                .with_parent(error)
                .into();
        };
        invalid_request.with_description(description).into()
    }

    /// `oidc.CheckSignature` with the keys of a client.
    async fn signature_error(&self, token: &str, client_id: &str) -> SignatureError {
        let jws = match Jws::parse(token, &ALGORITHMS) {
            Ok(jws) => jws,
            Err(ParseError::Malformed) => return SignatureError::Malformed,
            Err(ParseError::Algorithm) => return SignatureError::Algorithm,
        };
        let key_id = jws.key_id();
        if let Err(error) = self
            .storage
            .get_key_by_id_and_client_id(key_id, client_id)
            .await
        {
            return SignatureError::Invalid(format!("error fetching keys: {error}"));
        }
        SignatureError::Invalid(match jws.check_critical() {
            Err(error) => error,
            Ok(()) => "go-jose/go-jose: error in cryptographic primitive".to_string(),
        })
    }
}

enum SignatureError {
    Malformed,
    Algorithm,
    Invalid(String),
}

impl std::fmt::Display for SignatureError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SignatureError::Malformed => f.write_str("parsing of request failed"),
            SignatureError::Algorithm => f.write_str("signature algorithm not supported"),
            SignatureError::Invalid(reason) => write!(f, "invalid signature ({reason})"),
        }
    }
}

fn invalid_grant(description: impl Into<String>) -> Error {
    new_error(ErrorType::InvalidGrant).with_description(description)
}

fn parse_claims(assertion: &str) -> Result<Alias, Error> {
    let payload = jws::unverified_payload(assertion).map_err(|error| {
        new_error(ErrorType::InvalidRequest)
            .with_description(format!("parsing of request failed: {error}"))
    })?;
    let server_error =
        |error: JsonError| new_error(ErrorType::ServerError).with_description(error.to_string());
    let mut claims = Alias::default();
    json::from_slice(&payload, &mut claims).map_err(server_error)?;
    check_numbers(&payload).map_err(server_error)?;
    Ok(claims)
}

/// Go also decodes the claims to a map, which fails on a number that a float64 cannot hold.
fn check_numbers(json: &[u8]) -> Result<(), JsonError> {
    let mut end = 0;
    for (start, c) in jws::outside_strings(json) {
        if start < end || !matches!(c, b'-' | b'0'..=b'9') {
            continue;
        }
        let is_in_number = |c: &u8| matches!(c, b'+' | b'-' | b'.' | b'0'..=b'9' | b'e' | b'E');
        let length = json[start..].iter().position(|c| !is_in_number(c));
        end = length.map_or(json.len(), |length| start + length);
        let number = decode_utf8(&json[start..end]);
        if parse_float(&number, 64).is_err() {
            return Err(JsonError::Type {
                value: format!("number {number}"),
                go_type: "float64".to_string(),
                struct_name: String::new(),
                field: String::new(),
            });
        }
    }
    Ok(())
}

/// `CheckExpiration` and `CheckIssuedAt`.
fn check_times(claims: &Alias, now: Time) -> Result<(), String> {
    let later = add(now, OFFSET);
    if later >= claims.expires_at.as_time() {
        return Err("token has expired".to_string());
    }
    let issued_at = claims.issued_at.as_time();
    if issued_at == Time::default() {
        return Err("issuedAt of token is missing".to_string());
    }
    let latest = round_to_second(later);
    if issued_at > latest {
        return Err(format!(
            "issuedAt of token is in the future: (iat: {}, now with offset: {})",
            time_text(issued_at),
            time_text(latest)
        ));
    }
    let earliest = round_to_second(add(now, Duration(-MAX_AGE.0)));
    if issued_at < earliest {
        return Err(format!(
            "issuedAt of token is to old: must not be older than {}, but was {} ({} to old)",
            time_text(earliest),
            time_text(issued_at),
            age_text(earliest, issued_at)
        ));
    }
    Ok(())
}

fn add(time: Time, duration: Duration) -> Time {
    Time::from_unix(0, time.unix_nano().saturating_add(duration.0))
}

fn round_to_second(time: Time) -> Time {
    let half = Duration::SECOND.0 / 2;
    Time::from_unix(add(time, Duration(half)).unix(), 0)
}

/// `%v` of a time without a fraction. Go prints it in the zone of the server, here it is UTC; see
/// `docs/differences.md`.
fn time_text(time: Time) -> String {
    let text = time.format_rfc3339();
    format!("{} +0000 UTC", text.trim_end_matches('Z').replace('T', " "))
}

/// `%v` of `a.Sub(b)` for `a > b`, where neither has a fraction. Go stops at the largest duration.
fn age_text(a: Time, b: Time) -> String {
    let seconds = i128::from(a.unix()) - i128::from(b.unix());
    let is_too_long = seconds > i128::from(i64::MAX / Duration::SECOND.0);
    let (seconds, fraction) = if is_too_long {
        (i128::from(i64::MAX / Duration::SECOND.0), ".854775807")
    } else {
        (seconds, "")
    };
    let (hours, minutes) = (seconds / 3600, seconds / 60 % 60);
    let seconds = format!("{}{fraction}s", seconds % 60);
    match (hours, minutes) {
        (0, 0) => seconds,
        (0, _) => format!("{minutes}m{seconds}"),
        _ => format!("{hours}h{minutes}m{seconds}"),
    }
}
