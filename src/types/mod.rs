mod client_type;
mod color;
mod config;
mod config_vars;
mod consts;
mod errors;
pub(crate) mod rune;
mod service_mode;
#[allow(clippy::module_inception)]
mod types;

#[cfg(test)]
pub mod testinit;

#[cfg(test)]
mod color_test;
#[cfg(test)]
mod config_fixture_test;
#[cfg(test)]
mod config_util_test;
#[cfg(test)]
mod consts_test;
#[cfg(test)]
mod rune_test;
#[cfg(test)]
mod types_test;

pub use client_type::*;
pub use color::*;
pub use config::init_config;
pub use config_vars::*;
pub use consts::*;
pub use errors::*;
pub use rune::*;
pub use service_mode::*;
pub use types::*;
