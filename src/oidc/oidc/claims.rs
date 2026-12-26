//! The JSON of tokens and token responses.

use serde_json::Value;

use crate::go_struct;
use crate::gocompat::bson::{self, DecodeError, RawValue};
use crate::gocompat::error::Result;
use crate::gocompat::json::decode::{DecodeResult, Decoder, Fail, JsonError};
use crate::gocompat::json::{self, encode::write_string};
use crate::gocompat::{GoValue, Slice, time};

use super::super::language::{Tag, parse_locales};
use super::{CodeChallengeMethod, Display, ResponseMode, ResponseType};

/// Implements `GoValue` for a type of zitadel/oidc that has its own `UnmarshalJSON`.
/// Everything else behaves like the type it is made of.
macro_rules! json_type {
    ($name:ident, $encode:path, $decode:path) => {
        impl $crate::gocompat::GoValue for $name {
            fn go_type(&self) -> String {
                concat!("oidc.", stringify!($name)).to_string()
            }

            fn is_zero(&self) -> bool {
                $crate::gocompat::GoValue::is_zero(&self.0)
            }

            fn is_empty(&self) -> bool {
                $crate::gocompat::GoValue::is_empty(&self.0)
            }

            fn json_encode(&self, out: &mut Vec<u8>) -> $crate::gocompat::error::Result<()> {
                $encode(&self.0, out)
            }

            fn json_decode(
                &mut self,
                decoder: &mut $crate::gocompat::json::decode::Decoder<'_>,
            ) -> $crate::gocompat::json::decode::DecodeResult {
                $decode(self, decoder.raw_value())
                    .map_err($crate::gocompat::json::decode::Fail::Error)
            }

            fn bson_encode(&self, out: &mut Vec<u8>) -> $crate::gocompat::error::Result<u8> {
                $crate::gocompat::GoValue::bson_encode(&self.0, out)
            }

            fn bson_decode(
                &mut self,
                value: $crate::gocompat::bson::RawValue<'_>,
            ) -> ::std::result::Result<(), $crate::gocompat::bson::DecodeError> {
                $crate::gocompat::GoValue::bson_decode(&mut self.0, value)
            }

            fn go_string(&self) -> String {
                $crate::gocompat::GoValue::go_string(&self.0)
            }
        }
    };
}
pub(super) use json_type;

/// Seconds since 1970. Zero stands for the zero time.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Time(pub i64);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Audience(pub Slice<String>);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AuthenticationMethodsReferences(pub Slice<String>);

/// JSON and forms hold it as one string.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SpaceDelimitedArray(pub Slice<String>);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Locales(pub Slice<Tag>);

json_type!(Time, GoValue::json_encode, decode_time);
json_type!(Audience, GoValue::json_encode, decode_audience);
json_type!(
    AuthenticationMethodsReferences,
    GoValue::json_encode,
    decode_amr
);
json_type!(SpaceDelimitedArray, encode_joined, decode_space_delimited);
json_type!(Locales, GoValue::json_encode, decode_locales);

impl Time {
    pub fn as_time(self) -> time::Time {
        if self.0 == 0 {
            time::Time::default()
        } else {
            time::Time::from_unix(self.0, 0)
        }
    }
}

impl From<time::Time> for Time {
    fn from(time: time::Time) -> Self {
        Time(if time.is_zero() { 0 } else { time.unix() })
    }
}

/// Go adds the name of the field to a [`JsonError::Type`] that is returned as it is.
type Decoded<T = ()> = std::result::Result<T, JsonError>;

fn decode_any(data: &[u8]) -> Decoded<Value> {
    let mut value = Value::Null;
    json::from_slice(data, &mut value)?;
    Ok(value)
}

fn decode_time(target: &mut Time, data: &[u8]) -> Decoded {
    let fail = |error: String| JsonError::Other(format!("oidc.Time: {error}"));
    *target = match decode_any(data).map_err(|e| fail(e.to_string()))? {
        Value::Null => Time(0),
        // Out of range, Go gives the smallest integer on amd64, where Rust saturates.
        Value::Number(number) => match number.as_f64().unwrap_or_default() {
            seconds if (-(2f64.powi(63))..2f64.powi(63)).contains(&seconds) => Time(seconds as i64),
            _ => Time(i64::MIN),
        },
        Value::String(text) => time::parse(time::RFC3339, &text, chrono_tz::Tz::UTC)
            .map_err(|e| fail(e.to_string()))?
            .into(),
        other => {
            return Err(fail(format!(
                "unable to parse type {} with value {}",
                any_type(&other),
                any_text(&other)
            )));
        }
    };
    Ok(())
}

/// A value of another type leaves the target unchanged.
fn decode_audience(target: &mut Audience, data: &[u8]) -> Decoded {
    match decode_any(data)? {
        Value::Array(items) => target.0 = strings("oidc aud", &items)?,
        Value::String(text) => target.0 = [text].into_iter().collect(),
        _ => {}
    }
    Ok(())
}

fn decode_amr(target: &mut AuthenticationMethodsReferences, data: &[u8]) -> Decoded {
    let fail = |error: String| JsonError::Other(format!("oidc amr: {error}"));
    target.0 = match decode_any(data).map_err(|e| fail(e.to_string()))? {
        Value::Null => Slice::default(),
        Value::String(text) => [text].into_iter().collect(),
        Value::Array(items) => strings("oidc amr", &items)?,
        other => return Err(fail(format!("unsupported type: {}", any_type(&other)))),
    };
    Ok(())
}

fn decode_locales(target: &mut Locales, data: &[u8]) -> Decoded {
    let fail = |error: String| JsonError::Other(format!("oidc locales: {error}"));
    target.0 = match decode_any(data).map_err(|e| fail(e.to_string()))? {
        Value::Null => Slice::default(),
        Value::String(text) => parse_locales(text.split(' ')),
        Value::Array(items) => {
            parse_locales(strings("oidc locales", &items)?.iter().map(String::as_str))
        }
        other => return Err(fail(format!("unsupported type: {}", any_type(&other)))),
    };
    Ok(())
}

/// `gu.AssertInterfaces[string]`.
fn strings(context: &str, items: &[Value]) -> Decoded<Slice<String>> {
    let assert_string = |(i, item): (usize, &Value)| match item {
        Value::String(text) => Ok(text.clone()),
        other => Err(JsonError::Other(format!(
            "{context}: cannot assert {} of value {} to string at index {i}",
            any_type(other),
            any_text(other)
        ))),
    };
    items.iter().enumerate().map(assert_string).collect()
}

fn encode_joined(items: &Slice<String>, out: &mut Vec<u8>) -> Result<()> {
    write_string(out, items.join(" ").as_bytes());
    Ok(())
}

fn decode_space_delimited(target: &mut SpaceDelimitedArray, data: &[u8]) -> Decoded {
    let is_scope = |item: &&str| !item.is_empty() && !item.contains(' ');
    match decode_any(data)? {
        Value::Null => target.0 = [String::new()].into_iter().collect(),
        Value::String(text) => target.0 = split_spaces(&text),
        Value::Array(items)
            if !items.is_empty()
                && items
                    .iter()
                    .all(|item| item.as_str().as_ref().is_some_and(is_scope)) =>
        {
            target.0 = items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect();
        }
        _ => json::from_slice(data, &mut String::new())?,
    }
    Ok(())
}

/// `strings.Split(text, " ")`: an empty text gives one empty item.
pub fn split_spaces(text: &str) -> Slice<String> {
    text.split(' ').map(str::to_string).collect()
}

/// `%T` of what Go decodes any JSON value to.
fn any_type(value: &Value) -> &'static str {
    match value {
        Value::Null => "<nil>",
        Value::Bool(_) => "bool",
        Value::Number(_) => "float64",
        Value::String(_) => "string",
        Value::Array(_) => "[]interface {}",
        Value::Object(_) => "map[string]interface {}",
    }
}

/// `%v` of what Go decodes any JSON value to.
fn any_text(value: &Value) -> String {
    match value {
        Value::Array(items) => {
            let items: Vec<String> = items.iter().map(any_text).collect();
            format!("[{}]", items.join(" "))
        }
        Value::Object(entries) => {
            let entries: Vec<String> = entries
                .iter()
                .map(|(key, value)| format!("{key}:{}", any_text(value)))
                .collect();
            format!("map[{}]", entries.join(" "))
        }
        scalar => scalar.go_string(),
    }
}

/// The claim `act`. This provider never issues it, so only its form is checked.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ActorClaims;

impl GoValue for ActorClaims {
    fn go_type(&self) -> String {
        "oidc.ActorClaims".to_string()
    }

    fn is_zero(&self) -> bool {
        true
    }

    fn json_encode(&self, out: &mut Vec<u8>) -> Result<()> {
        out.extend_from_slice(b"null");
        Ok(())
    }

    fn json_decode(&mut self, decoder: &mut Decoder<'_>) -> DecodeResult {
        if decoder.take_null() {
            return Ok(());
        }
        if decoder.peek() != b'{' {
            return Err(Fail::Mismatch(decoder.describe()));
        }
        decoder.object(|decoder, key| match key.to_ascii_lowercase().as_slice() {
            b"act" => decoder.value(&mut ActorClaims),
            b"iss" | b"sub" => decoder.value(&mut String::new()),
            _ => {
                decoder.skip_value();
                Ok(())
            }
        })
    }

    fn bson_encode(&self, _: &mut Vec<u8>) -> Result<u8> {
        Ok(bson::NULL)
    }

    fn bson_decode(&mut self, _: RawValue<'_>) -> std::result::Result<(), DecodeError> {
        Ok(())
    }

    fn go_string(&self) -> String {
        "<nil>".to_string()
    }
}

go_struct! {
    /// `AccessTokenClaims` and `IDTokenClaims` in one, since the claims that only one of them has
    /// are left out of the other.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct TokenClaims {
        pub issuer: String => Issuer json:"iss,omitempty";
        pub subject: String => Subject json:"sub,omitempty";
        pub audience: Audience => Audience json:"aud,omitempty";
        pub expiration: Time => Expiration json:"exp,omitempty";
        pub issued_at: Time => IssuedAt json:"iat,omitempty";
        pub auth_time: Time => AuthTime json:"auth_time,omitempty";
        pub not_before: Time => NotBefore json:"nbf,omitempty";
        pub nonce: String => Nonce json:"nonce,omitempty";
        pub acr: String => AuthenticationContextClassReference json:"acr,omitempty";
        pub amr: AuthenticationMethodsReferences => AuthenticationMethodsReferences json:"amr,omitempty";
        pub authorized_party: String => AuthorizedParty json:"azp,omitempty";
        pub client_id: String => ClientID json:"client_id,omitempty";
        pub jwt_id: String => JWTID json:"jti,omitempty";
        pub actor: ActorClaims => Actor json:"act,omitempty";
        pub scopes: SpaceDelimitedArray => Scopes json:"scope,omitempty";
        pub access_token_hash: String => AccessTokenHash json:"at_hash,omitempty";
        pub code_hash: String => CodeHash json:"c_hash,omitempty";
    }

    /// `JWTTokenRequest`, under the name that Go decodes it with and prints in errors.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Alias {
        pub issuer: String => Issuer json:"iss";
        pub subject: String => Subject json:"sub";
        pub audience: Audience => Audience json:"aud";
        pub issued_at: Time => IssuedAt json:"iat";
        pub expires_at: Time => ExpiresAt json:"exp";
        pub jwt_id: String => JWTID json:"jti,omitempty";
    }

    /// The fields after the audience belong to the embedded `AuthRequest` in Go.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct RequestObject {
        pub issuer: String => Issuer json:"iss";
        pub audience: Audience => Audience json:"aud";
        pub scopes: SpaceDelimitedArray => Scopes json:"scope";
        pub response_type: ResponseType => ResponseType json:"response_type";
        pub client_id: String => ClientID json:"client_id";
        pub redirect_uri: String => RedirectURI json:"redirect_uri";
        pub state: String => State json:"state";
        pub nonce: String => Nonce json:"nonce";
        pub response_mode: ResponseMode => ResponseMode json:"response_mode";
        pub display: Display => Display json:"display";
        pub prompt: SpaceDelimitedArray => Prompt json:"prompt";
        pub max_age: Option<usize> => MaxAge json:"max_age";
        pub ui_locales: Locales => UILocales json:"ui_locales";
        pub id_token_hint: String => IDTokenHint json:"id_token_hint";
        pub login_hint: String => LoginHint json:"login_hint";
        pub acr_values: SpaceDelimitedArray => ACRValues json:"acr_values";
        pub code_challenge: String => CodeChallenge json:"code_challenge";
        pub code_challenge_method: CodeChallengeMethod => CodeChallengeMethod json:"code_challenge_method";
        pub request_param: String => RequestParam;
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct AccessTokenResponse {
        pub access_token: String => AccessToken json:"access_token,omitempty";
        pub token_type: String => TokenType json:"token_type,omitempty";
        pub refresh_token: String => RefreshToken json:"refresh_token,omitempty";
        pub expires_in: u64 => ExpiresIn json:"expires_in,omitempty";
        pub id_token: String => IDToken json:"id_token,omitempty";
        pub state: String => State json:"state,omitempty";
        pub scopes: SpaceDelimitedArray => Scope json:"scope,omitempty";
    }
}

impl RequestObject {
    pub fn from_json(data: &[u8]) -> std::result::Result<Self, JsonError> {
        let mut object = RequestObject::default();
        json::from_slice(data, &mut object).map_err(|error| match error {
            JsonError::Type {
                value,
                go_type,
                struct_name,
                field,
            } if !matches!(field.as_str(), "" | "iss" | "aud") => JsonError::Type {
                value,
                go_type,
                struct_name,
                field: format!("AuthRequest.{field}"),
            },
            error => error,
        })?;
        Ok(object)
    }
}
