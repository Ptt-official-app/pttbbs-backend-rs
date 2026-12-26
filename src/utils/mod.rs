//! Requests to go-pttbbs and Lemmy, e-mail and random values.

#[cfg(test)]
mod backend;
pub(crate) mod client;
mod email;
mod errors;
pub mod grpc;
mod http;
pub(crate) mod net;
mod random;
mod types;
pub(crate) mod url;

#[cfg(test)]
mod email_test;
#[cfg(test)]
mod http_test;
#[cfg(test)]
mod http_transport_test;
#[cfg(test)]
mod random_test;
#[cfg(test)]
pub mod testinit;
#[cfg(test)]
mod url_test;

#[cfg(test)]
pub use backend::*;
pub use email::*;
pub use errors::*;
pub use http::*;
pub use random::*;
