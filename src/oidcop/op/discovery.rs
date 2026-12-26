use axum::http::StatusCode;

use super::environment::Environment;
use super::jws::EDDSA;
use super::provider::{
    AUTH_PATH, END_SESSION_PATH, KEYS_PATH, Provider, REVOCATION_PATH, TOKEN_PATH, USERINFO_PATH,
};
use super::response::{self, Response};
use super::storage::Storage;
use crate::go_struct;
use crate::gocompat::Slice;
use crate::gocompat::base64::Encoding;
use crate::oidc::oidc;

const SUPPORTED_CLAIMS: [&str; 12] = [
    "sub",
    "aud",
    "exp",
    "iat",
    "iss",
    "auth_time",
    "nonce",
    "acr",
    "amr",
    "scopes",
    "client_id",
    "azp",
];

go_struct! {
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct DiscoveryConfiguration {
        pub issuer: String => Issuer json:"issuer";
        pub authorization_endpoint: String => AuthorizationEndpoint json:"authorization_endpoint";
        pub token_endpoint: String => TokenEndpoint json:"token_endpoint";
        pub introspection_endpoint: String => IntrospectionEndpoint json:"introspection_endpoint";
        pub userinfo_endpoint: String => UserinfoEndpoint json:"userinfo_endpoint";
        pub revocation_endpoint: String => RevocationEndpoint json:"revocation_endpoint";
        pub end_session_endpoint: String => EndSessionEndpoint json:"end_session_endpoint";
        pub device_authorization_endpoint: String => DeviceAuthorizationEndpoint json:"device_authorization_endpoint";
        pub jwks_uri: String => JwksURI json:"jwks_uri";
        pub scopes_supported: Slice<String> => ScopesSupported json:"scopes_supported";
        pub response_types_supported: Slice<String> => ResponseTypesSupported json:"response_types_supported";
        pub grant_types_supported: Slice<String> => GrantTypesSupported json:"grant_types_supported";
        pub subject_types_supported: Slice<String> => SubjectTypesSupported json:"subject_types_supported";
        pub id_token_signing_algs: Slice<String> => IDTokenSigningAlgValuesSupported json:"id_token_signing_alg_values_supported";
        pub request_object_signing_algs: Slice<String> => RequestObjectSigningAlgValuesSupported json:"request_object_signing_alg_values_supported";
        pub token_auth_methods: Slice<String> => TokenEndpointAuthMethodsSupported json:"token_endpoint_auth_methods_supported";
        pub token_auth_signing_algs: Slice<String> => TokenEndpointAuthSigningAlgValuesSupported json:"token_endpoint_auth_signing_alg_values_supported";
        pub revocation_auth_methods: Slice<String> => RevocationEndpointAuthMethodsSupported json:"revocation_endpoint_auth_methods_supported";
        pub revocation_auth_signing_algs: Slice<String> => RevocationEndpointAuthSigningAlgValuesSupported json:"revocation_endpoint_auth_signing_alg_values_supported";
        pub introspection_auth_methods: Slice<String> => IntrospectionEndpointAuthMethodsSupported json:"introspection_endpoint_auth_methods_supported";
        pub introspection_auth_signing_algs: Slice<String> => IntrospectionEndpointAuthSigningAlgValuesSupported json:"introspection_endpoint_auth_signing_alg_values_supported";
        pub claims_supported: Slice<String> => ClaimsSupported json:"claims_supported";
        pub code_challenge_methods_supported: Slice<String> => CodeChallengeMethodsSupported json:"code_challenge_methods_supported";
        pub ui_locales_supported: Slice<String> => UILocalesSupported json:"ui_locales_supported";
        pub request_parameter_supported: bool => RequestParameterSupported json:"request_parameter_supported";
        pub request_uri_parameter_supported: bool => RequestURIParameterSupported json:"request_uri_parameter_supported";
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct JSONWebKeySet {
        pub keys: Slice<RawJSONWebKey> => Keys json:"keys";
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct RawJSONWebKey {
        pub key_use: String => Use json:"use";
        pub kty: String => Kty json:"kty";
        pub kid: String => Kid json:"kid,omitempty";
        pub crv: String => Crv json:"crv";
        pub alg: String => Alg json:"alg";
        pub x: String => X json:"x";
    }
}

impl<S: Storage, E: Environment> Provider<S, E> {
    /// `op.Discover`. It advertises endpoints that the router of the backend does not have.
    pub(super) fn discovery(&self) -> Response {
        let auth_methods = strings(&[
            oidc::AUTH_METHOD_NONE,
            oidc::AUTH_METHOD_BASIC,
            oidc::AUTH_METHOD_POST,
            oidc::AUTH_METHOD_PRIVATE_KEY_JWT,
        ]);
        let assertion_algs = strings(&["RS256"]);
        let configuration = DiscoveryConfiguration {
            issuer: self.issuer.clone(),
            authorization_endpoint: self.endpoint(AUTH_PATH),
            token_endpoint: self.endpoint(TOKEN_PATH),
            introspection_endpoint: self.endpoint("/oauth/introspect"),
            userinfo_endpoint: self.endpoint(USERINFO_PATH),
            revocation_endpoint: self.endpoint(REVOCATION_PATH),
            end_session_endpoint: self.endpoint(END_SESSION_PATH),
            device_authorization_endpoint: self.endpoint("/device_authorization"),
            jwks_uri: self.endpoint(KEYS_PATH),
            scopes_supported: strings(&[oidc::SCOPE_OPEN_ID, oidc::SCOPE_OFFLINE_ACCESS]),
            response_types_supported: strings(&[
                oidc::RESPONSE_TYPE_CODE,
                oidc::RESPONSE_TYPE_ID_TOKEN_ONLY,
                oidc::RESPONSE_TYPE_ID_TOKEN,
            ]),
            grant_types_supported: strings(&[
                oidc::GRANT_TYPE_CODE,
                oidc::GRANT_TYPE_IMPLICIT,
                oidc::GRANT_TYPE_REFRESH_TOKEN,
                oidc::GRANT_TYPE_CLIENT_CREDENTIALS,
                oidc::GRANT_TYPE_BEARER,
            ]),
            subject_types_supported: strings(&["public"]),
            id_token_signing_algs: strings(&[EDDSA]),
            request_object_signing_algs: assertion_algs.clone(),
            token_auth_methods: auth_methods.clone(),
            token_auth_signing_algs: assertion_algs.clone(),
            revocation_auth_methods: auth_methods,
            revocation_auth_signing_algs: assertion_algs.clone(),
            introspection_auth_methods: strings(&[
                oidc::AUTH_METHOD_BASIC,
                oidc::AUTH_METHOD_PRIVATE_KEY_JWT,
            ]),
            introspection_auth_signing_algs: assertion_algs,
            claims_supported: strings(&SUPPORTED_CLAIMS),
            code_challenge_methods_supported: strings(&[oidc::CODE_CHALLENGE_METHOD_S256]),
            ui_locales_supported: strings(&["en"]),
            request_parameter_supported: true,
            request_uri_parameter_supported: false,
        };
        response::json(StatusCode::OK, Some(&configuration))
    }

    /// `op.Keys`.
    pub(super) fn keys(&self) -> Response {
        let signing_key = self.storage.signing_key();
        let public_key = signing_key.key.verifying_key();
        let key = RawJSONWebKey {
            key_use: "sig".to_string(),
            kty: "OKP".to_string(),
            kid: signing_key.id.clone(),
            crv: "Ed25519".to_string(),
            alg: EDDSA.to_string(),
            x: Encoding::RawUrl.encode(public_key.as_bytes()),
        };
        let keys = JSONWebKeySet {
            keys: vec![key].into(),
        };
        response::json(StatusCode::OK, Some(&keys))
    }
}

fn strings(items: &[&str]) -> Slice<String> {
    items.iter().map(|item| item.to_string()).collect()
}
