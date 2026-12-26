use std::sync::MutexGuard;

use super::config_vars::*;
use super::rune::init_big5;
use super::service_mode::{PRODUCTION, TEST};
use crate::testutil::serial;

/// The state between Go's `SetIsTest` and `UnsetIsTest`.
#[must_use = "the test state ends when this is dropped"]
pub struct TestState {
    _serial: MutexGuard<'static, ()>,
}

/// `SetIsTest`. Holds [`serial`] until it is dropped. Rust tests run in the root of the crate
/// instead of the package directory, so the paths of the data files are already right.
pub fn set_is_test() -> TestState {
    let serial = serial();
    SERVICE_MODE.set(TEST.into());
    init_big5().unwrap();
    TestState { _serial: serial }
}

impl Drop for TestState {
    fn drop(&mut self) {
        SERVICE_MODE.set(PRODUCTION.into());
    }
}
