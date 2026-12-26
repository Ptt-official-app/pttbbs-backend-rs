use super::REDIS_TIMEOUT_MILLI_TS;
use crate::gocompat::Duration;

/// The default 10 ms timeout is meant for production; a local Redis (e.g. in a docker VM)
/// sometimes exceeds it, making tests fail with context deadline exceeded.
pub const TEST_REDIS_TIMEOUT_MILLI_TS: Duration = Duration(1000);

/// The state between Go's `SetIsTest` and `UnsetIsTest`.
#[must_use = "the test state ends when this is dropped"]
pub struct TestState {
    original_redis_timeout: Duration,
}

/// `SetIsTest`. It does not hold `testutil::serial()`, because `schema::testinit` sets both states.
pub fn set_is_test() -> TestState {
    TestState {
        original_redis_timeout: REDIS_TIMEOUT_MILLI_TS.replace(TEST_REDIS_TIMEOUT_MILLI_TS),
    }
}

impl Drop for TestState {
    fn drop(&mut self) {
        REDIS_TIMEOUT_MILLI_TS.set(self.original_redis_timeout);
    }
}
