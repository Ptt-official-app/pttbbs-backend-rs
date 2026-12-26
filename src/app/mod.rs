//! The Go package `main`. It is a module of the library so that its tests share `testutil`.

mod graceful;
mod log;
mod main_init;
mod router;
mod signals;
mod start;
mod tools;

#[cfg(test)]
mod go_connection_test;
#[cfg(test)]
mod go_engine_test;
#[cfg(test)]
mod go_router_test;
#[cfg(test)]
mod go_server_test;
#[cfg(test)]
mod graceful_test;
#[cfg(test)]
mod log_test;
#[cfg(test)]
mod main_init_test;
#[cfg(test)]
mod main_test;
#[cfg(test)]
mod router_test;
#[cfg(test)]
mod start_test;
#[cfg(test)]
mod testinit;

pub use log::*;
pub use main_init::*;
pub use router::init_router;
pub use start::*;
pub use tools::*;
