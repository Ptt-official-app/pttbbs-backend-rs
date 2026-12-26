//! What the router needs of `gin`, `gin-contrib/cors` and the server of `net/http`. axum matches
//! paths, redirects and answers wrong methods in another way.

pub mod client_ip;
mod connection;
pub mod cors;
mod dates;
pub mod engine;
pub mod logger;
mod mime;
mod preface;
mod ranges;
mod redirect;
pub mod route;
pub mod server;
mod sniff;
mod static_files;
mod unread_body;

#[cfg(test)]
mod dates_test;
#[cfg(test)]
mod mime_test;
#[cfg(test)]
mod server_test;
#[cfg(test)]
mod texts_test;

pub use client_ip::TrustedProxies;
pub use cors::Cors;
pub use engine::{AddHeaders, Engine, Router};
pub use route::MatchedRoute;
