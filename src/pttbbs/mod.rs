//! The parts of go-pttbbs v0.26.13 that the backend uses, with the Go names.

#![allow(non_camel_case_types)]

pub mod api;
pub mod bbs;
pub mod cmsys;
#[cfg(test)]
mod config_fixture_test;
pub mod configutil;
pub mod ptt;
pub mod ptttype;
pub mod types;
#[cfg(test)]
mod types_test;
