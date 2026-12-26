use std::fmt;

use crate::go_struct;
use crate::gocompat;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorType {
    InvalidRequest,
    InvalidScope,
    InvalidClient,
    InvalidGrant,
    UnauthorizedClient,
    UnsupportedGrantType,
    ServerError,
    InteractionRequired,
    LoginRequired,
}

impl ErrorType {
    pub fn as_str(self) -> &'static str {
        match self {
            ErrorType::InvalidRequest => "invalid_request",
            ErrorType::InvalidScope => "invalid_scope",
            ErrorType::InvalidClient => "invalid_client",
            ErrorType::InvalidGrant => "invalid_grant",
            ErrorType::UnauthorizedClient => "unauthorized_client",
            ErrorType::UnsupportedGrantType => "unsupported_grant_type",
            ErrorType::ServerError => "server_error",
            ErrorType::InteractionRequired => "interaction_required",
            ErrorType::LoginRequired => "login_required",
        }
    }
}

/// The error of the OAuth and OpenID specifications, which is sent to the client as JSON or as
/// parameters of a redirect. The parent is for the log, except where Go prints it too.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub parent: Option<gocompat::Error>,
    pub error_type: ErrorType,
    pub description: String,
    pub state: String,
    is_redirect_disabled: bool,
}

/// `ErrInvalidGrant()` and the like. `ErrInvalidRequestRedirectURI()` is [`Error::redirect_uri`].
pub const fn new_error(error_type: ErrorType) -> Error {
    Error {
        parent: None,
        error_type,
        description: String::new(),
        state: String::new(),
        is_redirect_disabled: false,
    }
}

impl Error {
    /// `ErrInvalidRequestRedirectURI()`: the client must not be redirected with this error, since
    /// the redirect URI is what is wrong.
    pub const fn redirect_uri() -> Self {
        let mut error = new_error(ErrorType::InvalidRequest);
        error.is_redirect_disabled = true;
        error
    }

    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = description.into();
        self
    }

    pub fn with_parent(mut self, parent: impl fmt::Display) -> Self {
        self.parent = Some(gocompat::Error::from_display(parent));
        self
    }

    pub fn is_redirect_disabled(&self) -> bool {
        self.is_redirect_disabled
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ErrorType={}", self.error_type.as_str())?;
        if !self.description.is_empty() {
            write!(f, " Description={}", self.description)?;
        }
        if let Some(parent) = &self.parent {
            write!(f, " Parent={parent}")?;
        }
        Ok(())
    }
}

impl std::error::Error for Error {}

go_struct! {
    /// What `Error.MarshalJSON` writes.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ErrorResponse {
        pub error: String => Error json:"error";
        pub error_description: String => ErrorDescription json:"error_description,omitempty";
        pub state: String => State json:"state,omitempty";
    }
}

impl From<&Error> for ErrorResponse {
    fn from(error: &Error) -> Self {
        ErrorResponse {
            error: error.error_type.as_str().to_string(),
            error_description: error.description.clone(),
            state: error.state.clone(),
        }
    }
}
