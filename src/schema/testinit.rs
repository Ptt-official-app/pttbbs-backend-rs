use std::sync::OnceLock;
use std::thread::panicking;

use super::*;
use crate::db::rdb_set_nx;
use crate::db::testinit::TEST_REDIS_TIMEOUT_MILLI_TS;
use crate::gocompat::Duration;
use crate::gocompat::error::{Error, Result};
use crate::testutil::{block_on, mongo_dbname};
use crate::types::ACCESS_TOKEN_EXPIRE_TS_DURATION;

/// The state between Go's `SetIsTest` and `UnsetIsTest`. The databases are emptied at its end.
#[must_use = "the test state ends when this is dropped"]
pub struct TestState {
    original_redis_timeout: Duration,
}

/// `SetIsTest`. It does not hold `testutil::serial()`, so take `types::testinit::set_is_test()`
/// before it, and `db::testinit::set_is_test()` too.
pub fn set_is_test() -> TestState {
    // The databases are emptied with this timeout: a timed-out flush leaks keys to the next test.
    let original_redis_timeout = REDIS_TIMEOUT_MILLI_TS.replace(TEST_REDIS_TIMEOUT_MILLI_TS);
    MONGO_DBNAME.set(mongo_dbname().to_string());
    init_once();
    TestState {
        original_redis_timeout,
    }
}

/// `init` reports an error only the first time. A later test would fail for another reason.
fn init_once() {
    static FIRST: OnceLock<Result<()>> = OnceLock::new();
    if let Err(e) = FIRST.get_or_init(|| block_on(init())) {
        panic!("the first schema::init of the run failed: {e}");
    }
}

impl Drop for TestState {
    fn drop(&mut self) {
        let reset = block_on(reset_databases());
        // A second panic ends the process before the first one is reported.
        if !panicking() {
            reset.unwrap();
        }
        REDIS_TIMEOUT_MILLI_TS.set(self.original_redis_timeout);
    }
}

async fn reset_databases() -> Result<()> {
    let slots = [
        &ACCESS_TOKEN_C,
        &ARTICLE_C,
        &BOARD_C,
        &BOARD_BANUSER_C,
        &BOARD_FRIEND_C,
        &CLIENT_C,
        &COMMENT_C,
        &OIDC_KEY_C,
        &USER_C,
        &USER_ALOHA_C,
        &USER_FAVORITES_C,
        &USER_FAVORITES_META_C,
        &USER_FRIEND_C,
        &USER_ARTICLE_C,
        &USER_BOARD_C,
        &USER_REJECT_C,
        &USER_ID_EMAIL_C,
        &USER_EMAIL_C,
        &RANK_C,
        &USER_VISIT_C,
        &CONTENT_BLOCK_C,
        &MAN_ARTICLE_C,
        &MAN_CONTENT_BLOCK_C,
    ];
    for slot in slots {
        slot.get().drop().await?;
    }
    rdb().flush_db().await.map_err(Error::from_display)
}

/// Something that the backend never writes itself.
pub async fn store_null_access_token(access_token_id: &str) {
    let key = format!("{RDB_PREFIX_OIDC_OP_ACCESS_TOKEN}{access_token_id}");
    let expire = ACCESS_TOKEN_EXPIRE_TS_DURATION.get();
    rdb_set_nx(rdb(), &key, "null", expire).await.unwrap();
}

/// What the tests of this package need. The fields end in this order.
#[must_use = "the test state ends when this is dropped"]
pub(super) struct PackageTestState {
    _schema: TestState,
    _utils: crate::utils::BackendGuard,
    _db: crate::db::testinit::TestState,
    _types: crate::types::testinit::TestState,
}

/// `setupTest`
pub(super) fn setup_test() -> PackageTestState {
    let types = crate::types::testinit::set_is_test();
    let db = crate::db::testinit::set_is_test();
    let utils = crate::utils::testinit::set_is_test();
    PackageTestState {
        _schema: set_is_test(),
        _utils: utils,
        _db: db,
        _types: types,
    }
}
