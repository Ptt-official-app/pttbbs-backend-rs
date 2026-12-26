use std::io::Write;
use std::pin::{Pin, pin};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use tokio::sync::{Barrier, oneshot};
use tokio::time::timeout;

use super::queue::{TASK_TIMEOUT, close, queue_task, queue_task_with_timeout, start};
use super::{ERR_MAX_CAPACITY, ERR_QUEUE_SHUTDOWN, QUEUE_SIZE, WORKER_NUM};
use crate::go_test;
use crate::gocompat::error::{Error, Result};
use crate::testutil::{block_on, serial, spawn};

const PATIENCE: Duration = Duration::from_secs(3);

/// Puts the config back and closes the queue at the end.
struct TestQueue {
    _serial: MutexGuard<'static, ()>,
}

fn serial_queue() -> TestQueue {
    let queue = TestQueue { _serial: serial() };
    block_on(close_in_time());
    queue
}

/// `startTestPool`
fn start_test_queue(worker_num: isize, queue_size: isize) -> TestQueue {
    let queue = serial_queue();
    WORKER_NUM.set(worker_num);
    QUEUE_SIZE.set(queue_size);
    start().unwrap();
    queue
}

impl Drop for TestQueue {
    fn drop(&mut self) {
        // A failure here would hide the one of the test.
        let _ = block_on(async { timeout(PATIENCE, close()).await });
        WORKER_NUM.reset();
        QUEUE_SIZE.reset();
    }
}

async fn arrive<T>(signal: oneshot::Receiver<T>) -> T {
    let signal = timeout(PATIENCE, signal).await;
    signal.expect("timed out waiting for the queue").unwrap()
}

async fn close_in_time() {
    timeout(PATIENCE, close())
        .await
        .expect("the queue does not close");
}

async fn is_pending(mut future: Pin<&mut impl Future>) -> bool {
    tokio::select! {
        biased;
        _ = &mut future => false,
        _ = std::future::ready(()) => true,
    }
}

/// Occupies a worker until the returned sender is used or dropped.
async fn block_a_worker() -> oneshot::Sender<()> {
    let (start, started) = oneshot::channel();
    let (unblock, unblocked) = oneshot::channel::<()>();
    queue_task(async move {
        start.send(()).unwrap();
        let _ = unblocked.await;
        Ok(())
    })
    .unwrap();
    arrive(started).await;
    unblock
}

async fn nothing() -> Result<()> {
    Ok(())
}

fn count(counter: &Arc<AtomicUsize>) -> impl Future<Output = Result<()>> + Send + 'static {
    let counter = counter.clone();
    async move {
        counter.fetch_add(1, SeqCst);
        Ok(())
    }
}

#[test]
fn test_queue_lifecycle() {
    let _t = go_test!("TestQueueLifecycle");
    let closed = serial_queue();
    block_on(close_in_time());
    assert_eq!(queue_task(nothing()), Err(ERR_QUEUE_SHUTDOWN));
    drop(closed);

    let _queue = start_test_queue(1, 8);
    block_on(async {
        let unblock = block_a_worker().await;
        start().unwrap();
        let completed = Arc::new(AtomicUsize::new(0));
        for _ in 0..8 {
            queue_task(count(&completed)).unwrap();
        }
        // A new pool would have a free worker and an empty queue.
        assert_eq!(queue_task(nothing()), Err(ERR_MAX_CAPACITY));
        drop(unblock);

        close_in_time().await;
        assert_eq!(completed.load(SeqCst), 8);
        assert_eq!(queue_task(nothing()), Err(ERR_QUEUE_SHUTDOWN));
        start().unwrap();
        assert_eq!(queue_task(nothing()), Ok(()));
    });
}

#[test]
fn test_queue_capacity() {
    let _t = go_test!("TestQueueCapacity");
    let _queue = start_test_queue(1, 1);
    let rejected = Arc::new(AtomicUsize::new(0));
    block_on(async {
        let _unblock = block_a_worker().await;
        assert_eq!(queue_task(nothing()), Ok(()));
        assert_eq!(queue_task(count(&rejected)), Err(ERR_MAX_CAPACITY));
    });
    block_on(close_in_time());
    assert_eq!(rejected.load(SeqCst), 0, "a rejected task was executed");
}

#[test]
fn test_queue_close_waits_for_timed_out_task() {
    let _t = go_test!("TestQueueCloseWaitsForTimedOutTask");
    let _queue = start_test_queue(1, 1);
    block_on(async {
        let (unblock, unblocked) = oneshot::channel::<()>();
        let task = async {
            let _ = unblocked.await;
            Ok(())
        };
        queue_task_with_timeout(task, Duration::from_millis(10)).unwrap();
        // The only worker takes another task when the time of the first one is over.
        drop(block_a_worker().await);

        let mut first = pin!(close());
        // The task of `block_a_worker` may end a little later, and `close` waits for it as well.
        let closed = timeout(Duration::from_millis(50), first.as_mut()).await;
        assert!(closed.is_err());
        assert_eq!(start(), Err(ERR_QUEUE_SHUTDOWN));
        assert_eq!(queue_task(nothing()), Err(ERR_QUEUE_SHUTDOWN));
        let mut second = pin!(close());
        assert!(is_pending(second.as_mut()).await);
        assert!(is_pending(first.as_mut()).await);

        unblock.send(()).unwrap();
        timeout(PATIENCE, first).await.unwrap();
        timeout(PATIENCE, second).await.unwrap();
    });
}

/// Each of the submitters queues a task while the queue is closed `n_closes` times.
async fn submit_and_close(n_closes: usize) {
    let accepted = Arc::new(AtomicUsize::new(0));
    let completed = Arc::new(AtomicUsize::new(0));
    let submitters: Vec<_> = (0..100)
        .map(|_| {
            let (accepted, completed) = (accepted.clone(), completed.clone());
            spawn(async move {
                let task = async move {
                    tokio::task::yield_now().await;
                    completed.fetch_add(1, SeqCst);
                    Ok(())
                };
                match queue_task(task) {
                    Ok(()) => {
                        accepted.fetch_add(1, SeqCst);
                    }
                    Err(e) => assert_eq!(e, ERR_QUEUE_SHUTDOWN),
                }
            })
        })
        .collect();
    let closes: Vec<_> = (0..n_closes).map(|_| spawn(close())).collect();
    close_in_time().await;
    let completed_at_close = completed.load(SeqCst);
    for task in submitters.into_iter().chain(closes) {
        task.await.unwrap();
    }
    assert_eq!(accepted.load(SeqCst), completed_at_close);
    assert_eq!(accepted.load(SeqCst), completed.load(SeqCst));
}

#[test]
fn test_queue_concurrent_admission_and_close() {
    let _t = go_test!("TestQueueConcurrentAdmissionAndClose");
    let _queue = start_test_queue(1, 256);
    block_on(submit_and_close(0));
}

#[test]
fn submitting_and_closing_at_once_never_loses_a_task() {
    let _queue = start_test_queue(2, 256);
    block_on(async {
        for _ in 0..200 {
            start().unwrap();
            timeout(PATIENCE, submit_and_close(3)).await.unwrap();
        }
    });
}

#[test]
fn test_queue_invalid_config() {
    let _t = go_test!("TestQueueInvalidConfig");
    let _queue = serial_queue();
    for (worker_num, queue_size) in [(0, 1), (-1, 1), (1, -1)] {
        WORKER_NUM.set(worker_num);
        QUEUE_SIZE.set(queue_size);
        let expected = format!(
            "queue: WORKER_NUM must be positive and QUEUE_SIZE nonnegative (got {worker_num}, {queue_size})"
        );
        assert_eq!(start().unwrap_err().to_string(), expected);
        assert_eq!(queue_task(nothing()), Err(ERR_QUEUE_SHUTDOWN));
    }
}

#[test]
fn every_worker_runs_one_task_at_a_time() {
    let _queue = start_test_queue(3, 1);
    block_on(async {
        let everyone = Arc::new(Barrier::new(4));
        let (_unblock, unblocked) = tokio::sync::watch::channel(());
        for _ in 0..3 {
            let (everyone, mut unblocked) = (everyone.clone(), unblocked.clone());
            queue_task(async move {
                everyone.wait().await;
                let _ = unblocked.changed().await;
                Ok(())
            })
            .unwrap();
        }
        timeout(PATIENCE, everyone.wait()).await.unwrap();
        assert_eq!(queue_task(nothing()), Ok(()));
        assert_eq!(queue_task(nothing()), Err(ERR_MAX_CAPACITY));
    });
}

#[test]
fn a_queue_size_of_zero_is_no_limit() {
    let _queue = start_test_queue(1, 0);
    let completed = Arc::new(AtomicUsize::new(0));
    block_on(async {
        let unblock = block_a_worker().await;
        for _ in 0..5000 {
            queue_task(count(&completed)).unwrap();
        }
        drop(unblock);
        close_in_time().await;
    });
    assert_eq!(completed.load(SeqCst), 5000);
}

#[test]
fn the_tasks_that_wait_when_the_queue_is_closed_run_in_their_order() {
    let _queue = start_test_queue(1, 8);
    let order = Arc::new(Mutex::new(Vec::new()));
    block_on(async {
        let unblock = block_a_worker().await;
        for n in 0..8 {
            let order = order.clone();
            queue_task(async move {
                tokio::task::yield_now().await;
                order.lock().unwrap().push(n);
                Ok(())
            })
            .unwrap();
        }
        let mut closing = pin!(close());
        assert!(is_pending(closing.as_mut()).await);
        assert!(order.lock().unwrap().is_empty());
        drop(unblock);
        timeout(PATIENCE, closing).await.unwrap();
    });
    assert_eq!(*order.lock().unwrap(), Vec::from_iter(0..8));
}

#[test]
fn a_task_that_fails_or_panics_is_done_and_not_repeated() {
    let _queue = start_test_queue(1, 8);
    let (failed, panicked, completed) = (
        Arc::new(AtomicUsize::new(0)),
        Arc::new(AtomicUsize::new(0)),
        Arc::new(AtomicUsize::new(0)),
    );
    block_on(async {
        for _ in 0..2 {
            let failure = count(&failed);
            queue_task(async {
                failure.await?;
                Err(Error::new("a failure on purpose"))
            })
            .unwrap();
            let panic = count(&panicked);
            queue_task(async {
                panic.await?;
                panic!("a panic on purpose")
            })
            .unwrap();
            queue_task(count(&completed)).unwrap();
        }
        close_in_time().await;
        start().unwrap();
    });
    let counters = [failed, panicked, completed];
    assert_eq!(counters.map(|counter| counter.load(SeqCst)), [2, 2, 2]);
}

#[test]
fn a_task_that_fails_after_its_time_is_done_too() {
    let _queue = start_test_queue(1, 8);
    block_on(async {
        let (unblock, unblocked) = oneshot::channel::<()>();
        let task = async {
            let _ = unblocked.await;
            panic!("a panic on purpose")
        };
        queue_task_with_timeout(task, Duration::from_millis(1)).unwrap();
        drop(block_a_worker().await);
        drop(unblock);
        close_in_time().await;
    });
}

#[test]
fn the_queue_closes_when_nobody_waits_for_it_anymore() {
    let _queue = start_test_queue(1, 8);
    block_on(async {
        let unblock = block_a_worker().await;
        let gave_up = timeout(Duration::ZERO, close()).await;
        assert!(gave_up.is_err());
        assert_eq!(queue_task(nothing()), Err(ERR_QUEUE_SHUTDOWN));
        drop(unblock);
        close_in_time().await;
        start().unwrap();
        assert_eq!(queue_task(nothing()), Ok(()));
    });
}

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Write for Log {
    fn write(&mut self, text: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend(text);
        Ok(text.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn the_failures_of_tasks_are_logged() {
    let _queue = start_test_queue(1, 8);
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_writer(move || writer.clone());
    // The log is only that of this thread, so the tasks have to run on it.
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    tracing::subscriber::with_default(subscriber.finish(), || {
        runtime.block_on(async {
            queue_task(async { Err(Error::new("a failure on purpose")) }).unwrap();
            queue_task(async { panic!("a panic on purpose") }).unwrap();
            let (unblock, unblocked) = oneshot::channel::<()>();
            let late = async {
                let _ = unblocked.await;
                Err(Error::new("a late failure"))
            };
            queue_task_with_timeout(late, Duration::from_millis(1)).unwrap();
            // Waits until the time of the other one is over.
            queue_task(async {
                drop(unblock);
                Ok(())
            })
            .unwrap();
            close_in_time().await;
        })
    });
    let log = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    for text in [
        "a failure on purpose",
        "a panic on purpose",
        "context deadline exceeded",
        "a late failure",
    ] {
        assert!(log.contains(text), "{text} is not in the log:\n{log}");
    }
}

/// `defaultTimeout` of golang-queue, which is too long to wait for.
#[test]
fn a_worker_waits_an_hour_for_a_task() {
    assert_eq!(TASK_TIMEOUT.as_secs(), 3600);
}
