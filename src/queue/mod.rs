//! The queue that stores the comments of an article after the request has been answered.

mod comment;
mod config;
mod config_vars;
#[allow(clippy::module_inception)]
mod queue;

#[cfg(test)]
mod comment_test;
#[cfg(test)]
mod config_fixture_test;
#[cfg(test)]
mod go_cases_test;
#[cfg(test)]
mod queue_test;
#[cfg(test)]
pub mod testinit;

pub use comment::*;
pub use config::*;
pub use config_vars::*;
pub use queue::*;
