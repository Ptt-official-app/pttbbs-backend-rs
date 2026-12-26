use std::any::Any;
use std::sync::Arc;

use crate::configutil::Global;
use crate::gocompat::error::Result;

/// Answers in place of go-pttbbs. `url` is the route without `GO_PTTBBS_PREFIX`, `params` is the
/// `P` and `result` the `Option<R>` of [`backend_get::<P, R>`](super::backend_get).
///
/// A closure with the arguments of [`call`](Backend::call) is a `Backend` too.
pub trait Backend: Send + Sync {
    fn call(&self, url: &str, params: &dyn Any, result: &mut dyn Any) -> (isize, Result<()>);
}

impl<F> Backend for F
where
    F: Fn(&str, &dyn Any, &mut dyn Any) -> (isize, Result<()>) + Send + Sync,
{
    fn call(&self, url: &str, params: &dyn Any, result: &mut dyn Any) -> (isize, Result<()>) {
        self(url, params, result)
    }
}

type Replacement = Option<Arc<dyn Backend>>;

/// `None` sends real requests and e-mails.
static BACKEND: Global<Replacement> = Global::new(|| None);

pub(super) fn replacement() -> Replacement {
    BACKEND.get()
}

/// Puts the previous backend back when it is dropped.
#[must_use = "the backend is restored when this is dropped"]
pub struct BackendGuard {
    previous: Replacement,
}

impl Drop for BackendGuard {
    fn drop(&mut self) {
        BACKEND.set(self.previous.take());
    }
}

/// Lets `backend` answer every request instead of the network, and drops e-mails. The caller
/// holds `testutil::serial()`, or a guard that contains it, for as long as the replacement.
pub fn replace_backend(backend: Arc<dyn Backend>) -> BackendGuard {
    BackendGuard {
        previous: BACKEND.replace(Some(backend)),
    }
}
