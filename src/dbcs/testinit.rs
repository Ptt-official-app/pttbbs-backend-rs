/// The state between `setupTest` and `teardownTest`. The fields end in this order.
#[must_use = "the test state ends when this is dropped"]
pub(super) struct TestState {
    _schema: crate::schema::testinit::TestState,
    _db: crate::db::testinit::TestState,
    _types: crate::types::testinit::TestState,
}

/// `setupTest`
pub(super) fn setup_test() -> TestState {
    let types = crate::types::testinit::set_is_test();
    let db = crate::db::testinit::set_is_test();
    TestState {
        _schema: crate::schema::testinit::set_is_test(),
        _db: db,
        _types: types,
    }
}
