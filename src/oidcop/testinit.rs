use super::Storage;
use super::op::storage::SigningKey;
use crate::schema::testinit as schema;

/// What the tests of this package need. The fields end in this order.
#[must_use = "the test state ends when this is dropped"]
pub struct PackageTestState {
    _schema: schema::TestState,
    _utils: crate::utils::BackendGuard,
    _db: crate::db::testinit::TestState,
    _types: crate::types::testinit::TestState,
}

/// `setupTest`
pub fn setup_test() -> PackageTestState {
    let types = crate::types::testinit::set_is_test();
    let db = crate::db::testinit::set_is_test();
    let utils = crate::utils::testinit::set_is_test();
    PackageTestState {
        _schema: schema::set_is_test(),
        _utils: utils,
        _db: db,
        _types: types,
    }
}

/// `&Storage{}`. Rust has no storage without a key, so it has a fixed one.
pub fn storage() -> Storage {
    Storage {
        signing_key: SigningKey {
            id: "test".to_string(),
            key: ed25519_dalek::SigningKey::from_bytes(&[7; 32]),
        },
    }
}
