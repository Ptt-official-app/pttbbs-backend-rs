//! The OpenID provider of the backend: `op` with the databases of `schema` as its storage.

mod client;
pub mod consts;
pub mod errors;
pub mod op;
pub mod server;
pub mod signing_key;
pub mod storage;
mod utils;

#[cfg(all(test, feature = "go-compat"))]
mod go_calls_test;
#[cfg(all(test, feature = "go-compat"))]
mod go_compare_test;
#[cfg(all(test, feature = "go-compat"))]
mod go_flows_test;
#[cfg(all(test, feature = "go-compat"))]
mod go_storage_test;
#[cfg(all(test, feature = "go-compat"))]
mod profile;
#[cfg(test)]
mod server_test;
#[cfg(test)]
mod signing_key_test;
#[cfg(test)]
mod storage_client_test;
#[cfg(test)]
mod storage_consume_test;
#[cfg(test)]
mod storage_key_test;
#[cfg(test)]
mod storage_token_test;
#[cfg(test)]
mod storage_userinfo_test;
#[cfg(test)]
pub(crate) mod testinit;

pub use consts::*;
pub use errors::*;
pub use server::{PROVIDER, auth_callback_url, handle, new_provider};
pub use signing_key::load_signing_key;
pub use storage::Storage;
