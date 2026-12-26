use sha2::{Digest, Sha256};

use super::language::Tag;
use crate::gocompat::Slice;
use crate::gocompat::base64::Encoding;
use crate::{go_newtype, go_string_type, go_struct};

pub mod claims;
pub mod error;
pub mod introspection;
pub mod userinfo;

pub use error::{Error, ErrorType, new_error};

go_newtype! {
    #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct ResponseType(pub String);

    #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct ResponseMode(pub String);

    #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct GrantType(pub String);

    #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct AuthMethod(pub String);

    #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct Display(pub String);

    #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct CodeChallengeMethod(pub String);
}

go_string_type!(
    ResponseType,
    ResponseMode,
    GrantType,
    AuthMethod,
    Display,
    CodeChallengeMethod
);

pub const SCOPE_OPEN_ID: &str = "openid";
pub const SCOPE_PROFILE: &str = "profile";
pub const SCOPE_EMAIL: &str = "email";
pub const SCOPE_ADDRESS: &str = "address";
pub const SCOPE_PHONE: &str = "phone";
pub const SCOPE_OFFLINE_ACCESS: &str = "offline_access";

pub const RESPONSE_TYPE_CODE: &str = "code";
pub const RESPONSE_TYPE_ID_TOKEN: &str = "id_token token";
pub const RESPONSE_TYPE_ID_TOKEN_ONLY: &str = "id_token";

pub const DISPLAY_PAGE: &str = "page";
pub const DISPLAY_POPUP: &str = "popup";
pub const DISPLAY_TOUCH: &str = "touch";
pub const DISPLAY_WAP: &str = "wap";

pub const RESPONSE_MODE_QUERY: &str = "query";
pub const RESPONSE_MODE_FRAGMENT: &str = "fragment";
pub const RESPONSE_MODE_FORM_POST: &str = "form_post";

pub const PROMPT_NONE: &str = "none";
pub const PROMPT_LOGIN: &str = "login";
pub const PROMPT_CONSENT: &str = "consent";
pub const PROMPT_SELECT_ACCOUNT: &str = "select_account";

pub const GRANT_TYPE_CODE: &str = "authorization_code";
pub const GRANT_TYPE_REFRESH_TOKEN: &str = "refresh_token";
pub const GRANT_TYPE_CLIENT_CREDENTIALS: &str = "client_credentials";
pub const GRANT_TYPE_BEARER: &str = "urn:ietf:params:oauth:grant-type:jwt-bearer";
pub const GRANT_TYPE_TOKEN_EXCHANGE: &str = "urn:ietf:params:oauth:grant-type:token-exchange";
pub const GRANT_TYPE_IMPLICIT: &str = "implicit";
pub const GRANT_TYPE_DEVICE_CODE: &str = "urn:ietf:params:oauth:grant-type:device_code";

pub const AUTH_METHOD_BASIC: &str = "client_secret_basic";
pub const AUTH_METHOD_POST: &str = "client_secret_post";
pub const AUTH_METHOD_NONE: &str = "none";
pub const AUTH_METHOD_PRIVATE_KEY_JWT: &str = "private_key_jwt";

pub const CODE_CHALLENGE_METHOD_PLAIN: &str = "plain";
pub const CODE_CHALLENGE_METHOD_S256: &str = "S256";

go_struct! {
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct CodeChallenge {
        pub challenge: String => Challenge;
        pub method: CodeChallengeMethod => Method;
    }
}

/// The parameters of `/authorize`. They are decoded from a form by zitadel/schema, not by gin.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AuthRequest {
    pub scopes: Slice<String>,
    pub response_type: ResponseType,
    pub client_id: String,
    pub redirect_uri: String,

    pub state: String,
    pub nonce: String,

    pub response_mode: ResponseMode,
    pub display: Display,
    pub prompt: Slice<String>,
    pub max_age: Option<usize>,
    pub ui_locales: Slice<Tag>,
    pub id_token_hint: String,
    pub login_hint: String,
    pub acr_values: Slice<String>,

    pub code_challenge: String,
    pub code_challenge_method: CodeChallengeMethod,

    pub request_param: String,
}

pub fn new_sha_code_challenge(code: &str) -> String {
    Encoding::RawUrl.encode(&Sha256::digest(code))
}

/// An empty method is plain. An unsupported one never matches.
pub fn verify_code_challenge(challenge: Option<&CodeChallenge>, code_verifier: &str) -> bool {
    let Some(challenge) = challenge else {
        return false;
    };
    match challenge.method.0.as_str() {
        CODE_CHALLENGE_METHOD_S256 => new_sha_code_challenge(code_verifier) == challenge.challenge,
        "" | CODE_CHALLENGE_METHOD_PLAIN => code_verifier == challenge.challenge,
        _ => false,
    }
}
