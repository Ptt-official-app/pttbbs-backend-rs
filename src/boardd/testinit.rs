use std::sync::Arc;

use super::{BoardService, MockClient, replace_cli};
use crate::utils::grpc::ClientGuard;

/// The state between Go's `SetIsTest` and `UnsetIsTest`: [`MockClient`] answers every call. It does
/// not hold `testutil::serial()`, so take `types::testinit::set_is_test()` before it.
pub fn set_is_test() -> ClientGuard<dyn BoardService> {
    replace_cli(Arc::new(MockClient))
}
