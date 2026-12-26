//! The manager of `appleboy/graceful`: jobs that run until the shutdown and then have a limited time
//! to end.

use std::time::Duration;

use tokio::sync::watch;
use tokio::task::JoinSet;
use tokio::time::timeout;

use crate::cron::ShutdownSignal;
use crate::gocompat;
use crate::gocompat::panic::{panic_message, recover};

pub(super) struct Manager {
    shutdown: watch::Sender<bool>,
    jobs: JoinSet<()>,
}

impl Manager {
    pub(super) fn new() -> Self {
        Manager {
            shutdown: watch::Sender::new(false),
            jobs: JoinSet::new(),
        }
    }

    /// `AddRunningJob`. A job that panics has ended, and the others go on.
    pub(super) fn run<F>(&mut self, job: impl FnOnce(ShutdownSignal) -> F)
    where
        F: Future<Output: Send> + Send + 'static,
    {
        let job = job(self.shutdown.subscribe());
        self.jobs.spawn(async {
            if let Err(panic) = recover(job).await {
                tracing::error!("panic in running job: {}", panic_message(&*panic));
            }
        });
    }

    /// Tells the jobs to end and waits for them. Those that are left after `limit` go on until the
    /// program ends.
    pub(super) async fn shut_down(mut self, limit: Duration) {
        self.shutdown.send_replace(true);
        let all_jobs = async { while self.jobs.join_next().await.is_some() {} };
        if timeout(limit, all_jobs).await.is_ok() {
            tracing::info!("All jobs completed successfully");
            return;
        }
        self.jobs.detach_all();
        let limit = gocompat::Duration(limit.as_nanos() as i64);
        tracing::error!("Shutdown timeout ({limit}) exceeded, some jobs may not have completed");
    }
}
