use std::sync::Arc;

use super::{BackendGuard, replace_backend};
use crate::mockhttp;

/// The state between Go's `SetIsTest` and `UnsetIsTest`: `mockhttp` answers every request. It does
/// not hold `testutil::serial()`, so take `types::testinit::set_is_test()` before it.
#[must_use = "the test state ends when this is dropped"]
pub fn set_is_test() -> BackendGuard {
    replace_backend(Arc::new(mockhttp::http_post))
}
