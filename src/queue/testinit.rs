use super::{close, start};
use crate::testutil::block_on;

/// The state between Go's `SetIsTest` and `UnsetIsTest`. The accepted tasks are done at its end.
#[must_use = "the queue is closed when this is dropped"]
pub struct TestState(());

/// `SetIsTest`. It does not hold `testutil::serial()`. Take the guards of `types`, `db` and
/// `schema` before it, so that the tasks are done before the databases are emptied.
pub fn set_is_test() -> TestState {
    start().unwrap();
    TestState(())
}

impl Drop for TestState {
    fn drop(&mut self) {
        block_on(close());
    }
}
