use crate::go_struct;
use crate::gocompat::GoValue;
use crate::gocompat::error::{Error, Result};
use crate::pttbbs::api::GUEST;
use crate::pttbbs::bbs::UUserID;
use crate::types::ClientType;

/// What a handler returns. In Go it is the result, the status code and the error. A result always
/// has the status 200.
pub type ApiResult<R> = std::result::Result<R, Failure>;

/// What a handler for a redirect returns. In Go it is the path, the status code and the error.
/// Every redirect has the status 303.
pub type RedirectResult = ApiResult<Redirect>;

/// The params and the path of a handler.
pub trait Params: GoValue + Send + Sync {}

impl<T: GoValue + Send + Sync> Params for T {}

/// The status code and the error of a handler without a result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub status_code: isize,
    /// `None` is Go's nil, and shows the text of the status code.
    pub error: Option<Error>,
}

impl Failure {
    pub fn new(status_code: isize, error: Error) -> Self {
        Failure {
            status_code,
            error: Some(error),
        }
    }

    /// For a caller that has a status code of its own.
    pub fn with_status(self, status_code: isize) -> Self {
        Failure {
            status_code,
            ..self
        }
    }
}

/// Turns the errors of other packages into a [`Failure`].
pub trait OrFail<T> {
    /// `return nil, status_code, err`.
    fn or_fail(self, status_code: isize) -> ApiResult<T>;
}

impl<T> OrFail<T> for Result<T> {
    fn or_fail(self, status_code: isize) -> ApiResult<T> {
        self.map_err(|e| Failure::new(status_code, e))
    }
}

/// The same for `utils::backend_get` and `backend_post`, which return a status code of their own.
pub trait OrFailWithStatus<T> {
    fn or_fail_with_status(self) -> ApiResult<T>;
}

impl<T> OrFailWithStatus<T> for (isize, Result<T>) {
    fn or_fail_with_status(self) -> ApiResult<T> {
        let (status_code, result) = self;
        result.or_fail(status_code)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Redirect {
    pub path: String,
    /// Why the client is sent to a page about an error. It is not in the response.
    pub error: Option<Error>,
}

impl Redirect {
    pub fn to(path: String) -> Self {
        Redirect { path, error: None }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UserInfo {
    pub user_id: UUserID,
    pub username: String,
    pub is_over18: bool,
}

impl UserInfo {
    pub fn new(user_id: UUserID, is_over18: bool) -> Self {
        UserInfo {
            user_id,
            username: String::new(),
            is_over18,
        }
    }

    pub fn guest(is_over18: bool) -> Self {
        UserInfo::new(guest_id(), is_over18)
    }

    pub fn is_guest(&self) -> bool {
        self.user_id == guest_id()
    }
}

pub fn guest_id() -> UUserID {
    UUserID(GUEST.get())
}

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct ErrResult {
        pub msg: String => Msg;
        pub token_user: UUserID => TokenUser json:"tokenuser";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct ClientInfo {
        pub client_id: String => ClientID json:"c";
        pub client_type: ClientType => ClientType json:"t";
    }

    /// The params or the path of a handler without any, Go's `nil`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct NoParams {}
}
