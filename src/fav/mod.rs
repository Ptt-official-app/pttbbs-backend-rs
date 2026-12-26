mod consts;
mod errors;
#[allow(clippy::module_inception)] // The Go file name.
mod fav;
mod fav_mut;
mod fav_type;
mod types;

pub use consts::*;
pub use errors::*;
pub use fav::*;
pub use fav_mut::*;
pub use fav_type::*;
pub use types::*;

#[cfg(test)]
mod fav_test;
#[cfg(test)]
mod fav_type_test;
#[cfg(test)]
pub(crate) mod testcases_test;
