//! The gRPC client of mand.

mod config;
mod config_vars;
mod init;
mod service;

#[cfg(test)]
mod mand_test;
#[cfg(test)]
mod mock_client;
#[cfg(test)]
mod mock_testcases;
#[cfg(test)]
pub mod testinit;

/// Generated from `proto/`.
mod proto {
    #![allow(clippy::all)]
    tonic::include_proto!("pttbbs.man");
}

pub use config::*;
pub use config_vars::*;
pub use init::*;
#[cfg(test)]
pub use mock_client::*;
pub use proto::*;
pub use service::*;
