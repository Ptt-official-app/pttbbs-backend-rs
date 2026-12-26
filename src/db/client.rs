use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::time::Duration;

use mongodb::bson::{RawDocumentBuf, rawdoc};
use mongodb::event::EventHandler;
use mongodb::event::sdam::SdamEvent;
use mongodb::options::ClientOptions;
use mongodb::{Database, TopologyType};

use super::command::driver_error;
use super::deadline::with_timeout;
use super::{Collection, TIMEOUT_MILLI_TS};
use crate::gocompat::error::Result;

// The defaults of the Go driver, where the Rust driver has other ones.
const MAX_POOL_SIZE: u32 = 100;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);

/// The connection to one Mongo database. Clones share it.
#[derive(Clone)]
pub struct Client {
    pub(super) client: mongodb::Client,
    pub(super) database: Database,
    retryable_writes: Arc<RetryableWrites>,
}

/// Numbers the writes that the server may see twice, so that it runs them once.
#[derive(Default)]
struct RetryableWrites {
    /// A standalone server refuses numbered writes.
    is_supported: AtomicBool,
    /// One counter for all sessions, because a session from the pool of the driver does not tell
    /// which numbers it has used. Within a session, each number has to be higher than the last.
    last_number: AtomicI64,
}

impl Client {
    pub(super) fn has_retryable_writes(&self) -> bool {
        self.retryable_writes.is_supported.load(Ordering::Relaxed)
    }

    /// Only for a session that is already taken from the pool.
    pub(super) fn next_write_number(&self) -> i64 {
        let last = &self.retryable_writes.last_number;
        last.fetch_add(1, Ordering::Relaxed) + 1
    }

    /// Fails when the server does not answer within `TIMEOUT_MILLI_TS`.
    pub async fn new(protocol: &str, host: &str, port: isize, dbname: &str) -> Result<Self> {
        let options = ClientOptions::parse(format!("{protocol}://{host}:{port}"))
            .await
            .map_err(driver_error)?;
        Self::with_options(options, dbname).await
    }

    pub(super) async fn with_options(mut options: ClientOptions, dbname: &str) -> Result<Self> {
        let retryable_writes = Arc::new(RetryableWrites::default());
        let observer = Arc::clone(&retryable_writes);
        options.sdam_event_handler = Some(EventHandler::callback(move |event| {
            if let SdamEvent::TopologyDescriptionChanged(event) = event {
                match event.new_description.topology_type() {
                    TopologyType::Unknown => {}
                    known => observer
                        .is_supported
                        .store(known != TopologyType::Single, Ordering::Relaxed),
                }
            }
        }));
        #[cfg(test)]
        options
            .command_event_handler
            .get_or_insert_with(super::command_log::handler);
        options.max_pool_size = Some(MAX_POOL_SIZE);
        options.connect_timeout = Some(CONNECT_TIMEOUT);

        let client = mongodb::Client::with_options(options).map_err(driver_error)?;
        let client = Client {
            database: client.database(dbname),
            client,
            retryable_writes,
        };
        client.ping().await?;
        Ok(client)
    }

    pub async fn ping(&self) -> Result<()> {
        let ping: RawDocumentBuf = rawdoc! { "ping": 1 };
        with_timeout(TIMEOUT_MILLI_TS.get(), async {
            let admin = self.client.database("admin");
            admin.run_raw_command(ping).await.map_err(driver_error)
        })
        .await?;
        Ok(())
    }

    /// Every later operation fails at once, on all clones.
    pub async fn close(&self) {
        self.client.clone().shutdown().immediate(true).await;
    }

    pub fn collection(&self, name: &str) -> Collection {
        Collection::new(self.clone(), name)
    }
}
