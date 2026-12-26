//! Signed tokens, with the rules of go-jose for their headers.

use ed25519_dalek::{Signature, Signer, VerifyingKey};
use serde_json::{Map, Value};
use sha2::{Digest, Sha512};

use super::storage::SigningKey;
use crate::gocompat::GoValue;
use crate::gocompat::base64::Encoding;
use crate::gocompat::error::Result;
use crate::gocompat::json;
use crate::gocompat::json::decode::JsonError;
use crate::gocompat::json::encode::write_string;

pub const EDDSA: &str = "EdDSA";

const ED25519_KEY_SIZE: usize = 32;

pub struct Jws {
    header_json: Vec<u8>,
    header: Header,
    pub payload: Vec<u8>,
    signature: Vec<u8>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ParseError {
    Malformed,
    /// The algorithm is not one that the caller allows, `none` for example.
    Algorithm,
}

#[derive(Debug)]
struct Header {
    key_id: String,
    has_encoded_payload: bool,
    critical: Value,
}

pub fn sign(key: &SigningKey, claims: &dyn GoValue) -> Result<String> {
    let mut header = br#"{"alg":"EdDSA","kid":"#.to_vec();
    write_string(&mut header, key.id.as_bytes());
    header.extend_from_slice(br#","typ":"JWT"}"#);
    let encode = |data: &[u8]| Encoding::RawUrl.encode(data);
    let signing_input = format!("{}.{}", encode(&header), encode(&json::to_vec(claims)?));
    let signature = key.key.sign(signing_input.as_bytes());
    Ok(format!("{signing_input}.{}", encode(&signature.to_bytes())))
}

/// `oidc.ClaimHash`: `at_hash` and `c_hash` for EdDSA.
pub fn claim_hash(claim: &str) -> String {
    let hash = Sha512::digest(claim);
    Encoding::RawUrl.encode(&hash[..hash.len() / 2])
}

/// The payload of a token whose header and signature are not looked at. The error is that of
/// `oidc.ParseToken`.
pub fn unverified_payload(token: &str) -> std::result::Result<Vec<u8>, String> {
    let mut segments = token.splitn(4, '.');
    let (Some(_), Some(payload), Some(_), None) = (
        segments.next(),
        segments.next(),
        segments.next(),
        segments.next(),
    ) else {
        return Err("token contains an invalid number of segments".to_string());
    };
    Encoding::RawUrl
        .decode(payload.as_bytes())
        .map_err(|e| format!("malformed jwt payload: {e}"))
}

impl Jws {
    /// Only accepts tokens with one of the algorithms.
    pub fn parse(token: &str, algorithms: &[&str]) -> std::result::Result<Self, ParseError> {
        let mut parts = [const { Vec::new() }; 3];
        let mut segments = token.splitn(4, '.');
        for part in &mut parts {
            let segment = segments.next().ok_or(ParseError::Malformed)?;
            *part = Encoding::RawUrl
                .decode(segment.as_bytes())
                .map_err(|_| ParseError::Malformed)?;
        }
        if segments.next().is_some() {
            return Err(ParseError::Malformed);
        }
        let [header_json, payload, signature] = parts;
        Ok(Jws {
            header: Header::parse(&header_json, algorithms)?,
            header_json,
            payload,
            signature,
        })
    }

    pub fn key_id(&self) -> &str {
        &self.header.key_id
    }

    /// `checkSupportedCritical`, with its error text.
    pub fn check_critical(&self) -> std::result::Result<(), String> {
        let mismatch = |value: &Value, go_type: &str| {
            let kind = kind(value);
            format!("json: cannot unmarshal {kind} into Go value of type {go_type}")
        };
        let names = match &self.header.critical {
            Value::Null => return Ok(()),
            Value::Array(names) => names,
            other => return Err(mismatch(other, "[]string")),
        };
        if let Some(other) = names
            .iter()
            .find(|name| !name.is_string() && !name.is_null())
        {
            return Err(mismatch(other, "string"));
        }
        if names.iter().any(|name| name != "b64") {
            return Err("go-jose/go-jose: unsupported critical header".to_string());
        }
        Ok(())
    }

    /// Checks an EdDSA signature. The caller must have allowed no other algorithm.
    pub fn is_signed_by(&self, key: &VerifyingKey) -> bool {
        let Ok(signature) = Signature::from_slice(&self.signature) else {
            return false;
        };
        self.check_critical().is_ok() && self.verify(key, &signature)
    }

    /// Go encodes the decoded parts again, so it does not see unused bits in the base64.
    fn verify(&self, key: &VerifyingKey, signature: &Signature) -> bool {
        let mut signing_input = Encoding::RawUrl.encode(&self.header_json).into_bytes();
        signing_input.push(b'.');
        if self.header.has_encoded_payload {
            signing_input.extend_from_slice(Encoding::RawUrl.encode(&self.payload).as_bytes());
        } else {
            signing_input.extend_from_slice(&self.payload);
        }
        ed25519_dalek::Verifier::verify(key, &signing_input, signature).is_ok()
    }
}

impl Header {
    fn parse(data: &[u8], algorithms: &[&str]) -> std::result::Result<Self, ParseError> {
        let mut value = Value::Object(Map::new());
        let mut has_invalid_value = false;
        if !data.is_empty() {
            match json::from_slice(data, &mut value) {
                Ok(()) => {}
                // A number out of range only matters once the algorithm is accepted.
                Err(JsonError::Type { .. }) => has_invalid_value = true,
                Err(_) => return Err(ParseError::Malformed),
            }
        }
        let written = written_members(data);
        let nested = nested_members(&value);
        let Value::Object(mut members) = value else {
            return Err(ParseError::Malformed);
        };
        if members.len() != written.top_level {
            return Err(ParseError::Malformed);
        }
        let algorithm = members.get("alg").and_then(Value::as_str);
        if !algorithm.is_some_and(|algorithm| algorithms.contains(&algorithm)) {
            return Err(ParseError::Algorithm);
        }

        let has_repeated_member = nested != written.all;
        if has_invalid_value
            || has_repeated_member
            || !members.get("nonce").is_none_or(is_string_or_null)
            || !members.get("kid").is_none_or(is_string_or_null)
            || !members.get("jwk").is_none_or(is_acceptable_key)
            || !members.get("x5c").is_none_or(is_empty_or_null)
        {
            return Err(ParseError::Malformed);
        }
        Ok(Header {
            key_id: match members.remove("kid") {
                Some(Value::String(key_id)) => key_id,
                _ => String::new(),
            },
            has_encoded_payload: members.get("b64") != Some(&Value::Bool(false)),
            critical: members.remove("crit").unwrap_or_default(),
        })
    }
}

/// How many members the objects of a JSON text have. More than its value has after decoding means
/// that a name is repeated, which go-jose rejects.
#[derive(Debug, Default, PartialEq, Eq)]
struct MemberCount {
    top_level: usize,
    all: usize,
}

fn written_members(json: &[u8]) -> MemberCount {
    let mut count = MemberCount::default();
    let mut depth = 0usize;
    for (_, c) in outside_strings(json) {
        match c {
            b'{' | b'[' => depth += 1,
            b'}' | b']' => depth = depth.saturating_sub(1),
            b':' => {
                count.all += 1;
                count.top_level += usize::from(depth == 1);
            }
            _ => {}
        }
    }
    count
}

/// The bytes of a JSON text that are not in a string, with their positions.
pub fn outside_strings(json: &[u8]) -> impl Iterator<Item = (usize, u8)> {
    let mut is_in_string = false;
    let mut is_escaped = false;
    json.iter().copied().enumerate().filter(move |(_, c)| {
        if is_in_string {
            is_in_string = is_escaped || *c != b'"';
            is_escaped = !is_escaped && *c == b'\\';
            return false;
        }
        is_in_string = *c == b'"';
        !is_in_string
    })
}

fn nested_members(value: &Value) -> usize {
    match value {
        Value::Object(members) => {
            members.len() + members.values().map(nested_members).sum::<usize>()
        }
        Value::Array(items) => items.iter().map(nested_members).sum(),
        _ => 0,
    }
}

fn is_string_or_null(value: &Value) -> bool {
    value.is_string() || value.is_null()
}

fn is_empty_or_null(value: &Value) -> bool {
    value.is_null() || value.as_array().is_some_and(Vec::is_empty)
}

/// Whether go-jose can read the embedded key, which nothing uses. Only the Ed25519 form is known
/// here; see `docs/differences.md`.
fn is_acceptable_key(value: &Value) -> bool {
    let Value::Object(key) = value else {
        return value.is_null();
    };
    let is = |name: &str, expected: &str| key.get(name).is_some_and(|value| value == expected);
    let x = key.get("x").and_then(Value::as_str).unwrap_or_default();
    is("kty", "OKP")
        && is("crv", "Ed25519")
        && !key.contains_key("d")
        && Encoding::RawUrl
            .decode(x.as_bytes())
            .is_ok_and(|x| x.len() == ED25519_KEY_SIZE)
}

/// What Go calls the kind of a JSON value in its errors.
fn kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "bool",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}
