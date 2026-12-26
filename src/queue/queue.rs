use std::collections::VecDeque;
use std::pin::Pin;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::sync::watch;
use tokio::task::JoinError;

use super::config_vars::{QUEUE_SIZE, WORKER_NUM};
use crate::gocompat::error::{Error, Result};

pub const ERR_QUEUE_SHUTDOWN: Error = Error::new("queue has been closed and released");
pub const ERR_MAX_CAPACITY: Error = Error::new("golang-queue: maximum size limit reached");

/// The default of golang-queue. The time starts when a worker takes the task.
pub(super) const TASK_TIMEOUT: Duration = Duration::from_secs(60 * 60);

static POOL: Mutex<Option<Pool>> = Mutex::new(None);

struct Pool {
    worker_num: usize,
    /// Zero is no limit.
    queue_size: usize,
    queued: VecDeque<Task>,
    n_busy_workers: usize,
    /// Includes the tasks that go on without a worker, because their time is over.
    n_unfinished: usize,
    is_closing: bool,
    /// Never used to send: those who wait for the end of the pool see it being dropped.
    alive: watch::Sender<()>,
}

struct Task {
    future: Pin<Box<dyn Future<Output = Result<()>> + Send>>,
    timeout: Duration,
}

fn lock_pool() -> MutexGuard<'static, Option<Pool>> {
    POOL.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Does nothing when the queue is already running.
pub fn start() -> Result<()> {
    let mut slot = lock_pool();
    if let Some(pool) = slot.as_ref() {
        return match pool.is_closing {
            true => Err(ERR_QUEUE_SHUTDOWN),
            false => Ok(()),
        };
    }
    let config = (WORKER_NUM.get(), QUEUE_SIZE.get());
    let (Ok(worker_num @ 1..), Ok(queue_size)) = (config.0.try_into(), config.1.try_into()) else {
        return Err(Error::from_display(format!(
            "queue: WORKER_NUM must be positive and QUEUE_SIZE nonnegative (got {}, {})",
            config.0, config.1
        )));
    };
    *slot = Some(Pool {
        worker_num,
        queue_size,
        queued: VecDeque::new(),
        n_busy_workers: 0,
        n_unfinished: 0,
        is_closing: false,
        alive: watch::Sender::new(()),
    });
    tracing::info!("queue.Start: client start");
    Ok(())
}

/// Runs the task once, even when it fails: a comment task writes to the database several times and
/// cannot simply be repeated. The task must not call [`start`] or [`close`]. An `Ok` means that
/// [`close`] waits for it.
pub(super) fn queue_task(task: impl Future<Output = Result<()>> + Send + 'static) -> Result<()> {
    queue_task_with_timeout(task, TASK_TIMEOUT)
}

/// The timeout only makes the worker free for the next task. The task itself goes on.
pub(super) fn queue_task_with_timeout(
    task: impl Future<Output = Result<()>> + Send + 'static,
    timeout: Duration,
) -> Result<()> {
    let mut slot = lock_pool();
    let Some(pool) = slot.as_mut().filter(|pool| !pool.is_closing) else {
        return Err(ERR_QUEUE_SHUTDOWN);
    };
    if pool.queue_size > 0 && pool.queued.len() >= pool.queue_size {
        return Err(ERR_MAX_CAPACITY);
    }
    pool.n_unfinished += 1;
    pool.queued.push_back(Task {
        future: Box::pin(task),
        timeout,
    });
    pool.employ_workers();
    Ok(())
}

impl Pool {
    fn employ_workers(&mut self) {
        while self.n_busy_workers < self.worker_num {
            let Some(task) = self.queued.pop_front() else {
                return;
            };
            self.n_busy_workers += 1;
            tokio::spawn(run(task));
        }
    }
}

async fn run(task: Task) {
    // In a task of its own, so that a panic ends here.
    let mut running = tokio::spawn(task.future);
    match tokio::time::timeout(task.timeout, &mut running).await {
        Ok(result) => {
            log_failure(result);
            release_worker();
        }
        Err(_) => {
            tracing::error!("queue: runtime error: context deadline exceeded");
            release_worker();
            log_failure(running.await);
        }
    }
    finish_task();
}

fn log_failure(result: std::result::Result<Result<()>, JoinError>) {
    match result {
        Ok(Ok(())) => {}
        Ok(Err(e)) => tracing::error!("queue: runtime error: {e}"),
        Err(e) => tracing::error!("queue: panic error: {e}"),
    }
}

fn release_worker() {
    if let Some(pool) = lock_pool().as_mut() {
        pool.n_busy_workers -= 1;
        pool.employ_workers();
    }
}

/// The last task ends the pool, not [`close`]: the future of [`close`] can be dropped early.
fn finish_task() {
    let mut slot = lock_pool();
    if let Some(pool) = slot.as_mut() {
        pool.n_unfinished -= 1;
    }
    end_closed_pool(&mut slot);
}

fn end_closed_pool(slot: &mut Option<Pool>) {
    if slot
        .take_if(|pool| pool.is_closing && pool.n_unfinished == 0)
        .is_some()
    {
        tracing::info!("queue.Close: done");
    }
}

/// Refuses new tasks and waits until the accepted ones are done. It may be called at any time and
/// several times at once.
pub async fn close() {
    let mut alive = {
        let mut slot = lock_pool();
        let Some(pool) = slot.as_mut() else {
            return;
        };
        pool.is_closing = true;
        let alive = pool.alive.subscribe();
        end_closed_pool(&mut slot);
        alive
    };
    let _ = alive.changed().await;
}
