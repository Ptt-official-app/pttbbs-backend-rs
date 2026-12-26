//! The types of zitadel/oidc v3.55.1. The protocol is in `oidcop::op`.

pub mod language;
#[allow(clippy::module_inception)]
pub mod oidc;
pub mod op;

#[cfg(test)]
mod oidc_test;
