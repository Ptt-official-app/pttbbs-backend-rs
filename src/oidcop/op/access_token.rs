use super::environment::Environment;
use super::jws::{self, EDDSA, Jws};
use super::provider::Provider;
use super::storage::{
    AuthRequest, Client, RefreshTokenRequest, Result, SigningKey, Storage, StorageTokenRequest,
    TokenRequest,
};
use crate::gocompat::Slice;
use crate::gocompat::gostring::decode_utf8;
use crate::gocompat::json;
use crate::gocompat::time::{Duration, Time};
use crate::oidc::oidc;
use crate::oidc::oidc::claims::{Audience, TokenClaims};
use crate::oidc::op::{ACCESS_TOKEN_TYPE_JWT, AccessTokenType};

/// What `op.CreateAccessToken` returns. The refresh token is empty if there is none.
#[derive(Default)]
pub struct CreatedTokens {
    pub access_token: String,
    pub refresh_token: String,
    pub validity: Duration,
}

pub struct TokenOwner {
    pub token_id: String,
    pub subject: String,
}

impl<S: Storage, E: Environment> Provider<S, E> {
    /// `op.CreateAccessToken`. The current refresh token is replaced; it is empty if the user has
    /// just logged in.
    pub async fn create_access_token(
        &self,
        mut request: StorageTokenRequest<'_, S>,
        access_token_type: AccessTokenType,
        client: &S::Client,
        current_refresh_token: &str,
    ) -> Result<CreatedTokens> {
        let (id, refresh_token, expiration) = if needs_refresh_token(&request, client) {
            self.storage
                .create_access_and_refresh_tokens(reborrow(&mut request), current_refresh_token)
                .await?
        } else {
            let (id, expiration) = self
                .storage
                .create_access_token(reborrow(&mut request))
                .await?;
            (id, String::new(), expiration)
        };
        let now = self.environment.now();
        let subject = request.subject().await;
        let access_token = if access_token_type == ACCESS_TOKEN_TYPE_JWT {
            let claims = TokenClaims {
                issuer: self.issuer.clone(),
                subject,
                audience: audience_or_client(request.audience(), client.id()),
                expiration: expiration.into(),
                issued_at: now.into(),
                not_before: now.into(),
                client_id: client.id().to_string(),
                jwt_id: id,
                ..Default::default()
            };
            jws::sign(self.storage.signing_key(), &claims)?
        } else {
            self.crypto
                .encrypt(&self.environment, &format!("{id}:{subject}"))
        };
        Ok(CreatedTokens {
            access_token,
            refresh_token,
            validity: Duration(expiration.unix_nano().saturating_sub(now.unix_nano())),
        })
    }

    /// `op.VerifyAccessToken`: the claims of an access token that this provider has signed and
    /// that has not expired. Whether it is revoked is up to the caller.
    pub fn verify_access_token(&self, token: &str) -> Option<TokenClaims> {
        verify(
            token,
            self.storage.signing_key(),
            &self.issuer,
            self.environment.now(),
        )
    }

    /// `getTokenIDAndSubject`, for opaque tokens as well as JWTs.
    pub(super) fn token_owner(&self, access_token: &str) -> Option<TokenOwner> {
        if let Some(text) = self.crypto.decrypt(access_token) {
            let text = decode_utf8(&text);
            let (token_id, subject) = text.split_once(':')?;
            if subject.contains(':') {
                return None;
            }
            return Some(TokenOwner {
                token_id: token_id.to_string(),
                subject: subject.to_string(),
            });
        }
        let claims = self.verify_access_token(access_token)?;
        Some(TokenOwner {
            token_id: claims.jwt_id,
            subject: claims.subject,
        })
    }
}

fn verify(token: &str, key: &SigningKey, issuer: &str, now: Time) -> Option<TokenClaims> {
    let jws = Jws::parse(token, &[EDDSA]).ok()?;
    let is_known_key = jws.key_id().is_empty() || jws.key_id() == key.id;
    if !is_known_key || !jws.is_signed_by(&key.key.verifying_key()) {
        return None;
    }
    let mut claims = TokenClaims::default();
    json::from_slice(&jws.payload, &mut claims).ok()?;
    let is_valid = claims.issuer == issuer && now < claims.expiration.as_time();
    is_valid.then_some(claims)
}

fn needs_refresh_token<A: AuthRequest, R: RefreshTokenRequest>(
    request: &TokenRequest<'_, A, R>,
    client: &impl Client,
) -> bool {
    match request {
        TokenRequest::Auth(request) => {
            let is_offline = |scope: &String| scope == oidc::SCOPE_OFFLINE_ACCESS;
            request.scopes().iter().any(is_offline)
                && request.response_type().0 == oidc::RESPONSE_TYPE_CODE
                && has_grant_type(client, oidc::GRANT_TYPE_REFRESH_TOKEN)
        }
        TokenRequest::Refresh(_) => true,
        TokenRequest::Jwt(_) => false,
    }
}

/// `ValidateGrantType`.
pub fn has_grant_type(client: &impl Client, grant_type: &str) -> bool {
    client
        .grant_types()
        .iter()
        .any(|grant| grant.0 == grant_type)
}

fn audience_or_client(audience: &Slice<String>, client_id: &str) -> Audience {
    if audience.is_empty() {
        return Audience([client_id.to_string()].into_iter().collect());
    }
    Audience(audience.clone())
}

pub fn reborrow<'a, A, R>(request: &'a mut TokenRequest<'_, A, R>) -> TokenRequest<'a, A, R> {
    match request {
        TokenRequest::Auth(request) => TokenRequest::Auth(request),
        TokenRequest::Refresh(request) => TokenRequest::Refresh(request),
        TokenRequest::Jwt(request) => TokenRequest::Jwt(request),
    }
}
