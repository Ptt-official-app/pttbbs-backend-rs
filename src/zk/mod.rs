//! The proxy in front of the ZK verifier, which is a service of its own.

mod reverse_proxy;
pub mod types;
mod upload;
#[allow(clippy::module_inception)] // The Go file name.
mod zk;

#[cfg(all(test, feature = "go-compat"))]
mod go_proxy_test;
#[cfg(all(test, feature = "go-compat"))]
mod go_upload_test;
#[cfg(test)]
mod reverse_proxy_test;
#[cfg(test)]
mod upload_test;
#[cfg(test)]
mod zk_test;

pub(crate) use reverse_proxy::contains_token;
pub use zk::{ZkProxy, new_zk_link_verify_proxy, new_zk_proxy};
