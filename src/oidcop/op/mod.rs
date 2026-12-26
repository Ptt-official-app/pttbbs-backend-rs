//! The OpenID provider: `pkg/op` of zitadel/oidc v3.55.1 with the options of `oidcop/server.go`.

pub mod access_token;
mod assertion;
mod auth_request;
mod auth_response;
mod cors;
mod crypto;
mod discovery;
pub mod environment;
mod error;
#[cfg(test)]
mod flow_test;
pub mod form;
mod form_post;
#[cfg(test)]
mod hostile_test;
mod jws;
pub(crate) mod media_type;
mod multipart;
pub mod provider;
#[cfg(test)]
mod replay_test;
pub mod response;
mod schema;
mod session;
pub mod storage;
#[cfg(test)]
mod storage_test;
mod token;
mod token_request;
mod token_revocation;
mod url;
mod userinfo;

pub use provider::{Config, Provider};
pub use storage::Storage;
