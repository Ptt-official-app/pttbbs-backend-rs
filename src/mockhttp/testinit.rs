use super::FAVORITES_VERSION;

/// The state between Go's `SetIsTest` and `UnsetIsTest`. It does not hold `testutil::serial()`.
#[must_use = "the test state ends when this is dropped"]
pub struct TestState;

pub fn set_is_test() -> TestState {
    FAVORITES_VERSION.set(0);
    TestState
}

impl Drop for TestState {
    fn drop(&mut self) {
        FAVORITES_VERSION.set(0);
    }
}
