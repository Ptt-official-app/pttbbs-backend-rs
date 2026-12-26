//! Go's `error`: a text that reaches logs and clients, compared by identity for the sentinels.

use std::borrow::Cow;
use std::fmt;
use std::io::ErrorKind;

/// The error type of the ported packages. Declare Go's sentinel errors as constants:
/// `pub const ERR_NO_RECORD: Error = Error::new("no record");`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error(Cow<'static, str>);

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    /// `errors.New`.
    pub const fn new(text: &'static str) -> Self {
        Error(Cow::Borrowed(text))
    }

    /// `fmt.Errorf`, or an error of a library: `.map_err(Error::from_display)?`.
    pub fn from_display(error: impl fmt::Display) -> Self {
        Error(Cow::Owned(error.to_string()))
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

/// `os.ReadFile`, with Go's error texts.
pub fn read_file(path: &str) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(|e| {
        let operation = match e.kind() {
            ErrorKind::IsADirectory => "read",
            _ => "open",
        };
        let reason = e.to_string();
        // Rust writes "No such file or directory (os error 2)".
        let reason = reason
            .split_once(" (os error")
            .map_or(reason.as_str(), |(text, _)| text)
            .to_lowercase();
        Error::from_display(format!("{operation} {path}: {reason}"))
    })
}
