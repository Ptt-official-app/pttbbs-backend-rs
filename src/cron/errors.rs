use crate::gocompat::error::{Error, Result};

pub const ERR_PANIC: Error = Error::new("panic");

pub(super) fn check_status_code(status_code: isize) -> Result<()> {
    if status_code != 200 {
        let message = format!("invalid statusCode: statusCode: {status_code}");
        return Err(Error::from_display(message));
    }
    Ok(())
}
