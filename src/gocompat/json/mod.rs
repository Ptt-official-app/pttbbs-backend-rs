//! `encoding/json` of Go 1.26 (the v1 implementation).

pub mod decode;
pub mod encode;
mod scanner;

pub use decode::{JsonError, from_slice, from_stream, stream_read_length};
pub use encode::{to_string, to_vec};
