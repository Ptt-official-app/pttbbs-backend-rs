use std::sync::Arc;

use super::{BoardService, GRPC_HOST};
use crate::gocompat::error::Result;
#[cfg(test)]
use crate::utils::grpc::ClientGuard;
use crate::utils::grpc::{ClientSlot, GrpcConnection};

static CLI: ClientSlot<dyn BoardService> = ClientSlot::empty();

/// This will be used in api. Panics before [`init`], as in Go.
pub fn cli() -> Arc<dyn BoardService> {
    CLI.get()
}

/// Needs a tokio runtime. boardd does not have to be up.
pub fn init() -> Result<()> {
    CLI.init(|| Arc::new(GrpcConnection::new(&GRPC_HOST.get())))
}

/// Lets `client` answer every call. The caller holds `testutil::serial()`, or a guard that contains
/// it, for as long as the replacement.
#[cfg(test)]
pub fn replace_cli(client: Arc<dyn BoardService>) -> ClientGuard<dyn BoardService> {
    CLI.replace(client)
}
