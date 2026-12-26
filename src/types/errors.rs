use std::fmt::Display;

use crate::gocompat::Error;

pub fn err_recover(err: impl Display) -> Error {
    Error::from_display(format!("(recover) {err}"))
}
