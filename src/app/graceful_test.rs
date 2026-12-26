use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tokio::task::yield_now;
use tokio::time::{Instant, sleep};

use super::graceful::Manager;
use super::log_test::logged;
use crate::cron::sleep_ctx;
use crate::gocompat;

/// The log of `test`, whose clock moves by itself when everything waits for it.
fn run(test: impl Future<Output = ()>) -> String {
    let mut runtime = tokio::runtime::Builder::new_current_thread();
    let runtime = runtime.enable_time().start_paused(true).build().unwrap();
    logged(|| runtime.block_on(test))
}

/// Ends `after` the shutdown has begun, and then sets the flag.
fn slow_job(manager: &mut Manager, after: Duration) -> Arc<AtomicBool> {
    let is_done = Arc::new(AtomicBool::new(false));
    let shared = is_done.clone();
    manager.run(|shutdown| async move {
        while sleep_ctx(&shutdown, gocompat::Duration::from_secs(60)).await {}
        sleep(after).await;
        shared.store(true, Ordering::SeqCst);
    });
    is_done
}

#[test]
fn the_shutdown_waits_for_every_job() {
    let log = run(async {
        let mut manager = Manager::new();
        let first = slow_job(&mut manager, Duration::from_secs(1));
        let second = slow_job(&mut manager, Duration::from_secs(29));
        sleep(Duration::from_secs(100)).await;
        assert!(!first.load(Ordering::SeqCst));

        let start = Instant::now();
        manager.shut_down(Duration::from_secs(30)).await;
        assert_eq!(start.elapsed().as_secs(), 29);
        assert!(first.load(Ordering::SeqCst) && second.load(Ordering::SeqCst));
    });
    assert!(
        log.ends_with(" level=info msg=\"All jobs completed successfully\"\n"),
        "{log}"
    );
}

#[test]
fn the_shutdown_does_not_wait_longer_than_its_limit() {
    let log = run(async {
        let mut manager = Manager::new();
        let job = slow_job(&mut manager, Duration::from_secs(31));
        let start = Instant::now();
        manager.shut_down(Duration::from_secs(30)).await;
        assert_eq!(start.elapsed().as_secs(), 30);
        assert!(!job.load(Ordering::SeqCst));

        // It goes on as long as the program does.
        sleep(Duration::from_secs(2)).await;
        assert!(job.load(Ordering::SeqCst));
    });
    let error = "Shutdown timeout (30s) exceeded, some jobs may not have completed";
    assert_eq!(log.lines().count(), 1, "{log}");
    assert!(
        log.ends_with(&format!(" level=error msg=\"{error}\"\n")),
        "{log}"
    );
}

#[test]
fn a_job_that_panics_does_not_end_the_others() {
    let log = run(async {
        let mut manager = Manager::new();
        manager.run(|_| async {
            yield_now().await;
            panic!("no board");
        });
        let other = slow_job(&mut manager, Duration::from_secs(1));
        sleep(Duration::from_secs(10)).await;
        assert!(!other.load(Ordering::SeqCst));
        manager.shut_down(Duration::from_secs(30)).await;
        assert!(other.load(Ordering::SeqCst));
    });
    let lines: Vec<&str> = log.lines().collect();
    assert_eq!(lines.len(), 2, "{log}");
    assert!(lines[0].ends_with(" level=error msg=\"panic in running job: no board\""));
    assert!(lines[1].ends_with(" level=info msg=\"All jobs completed successfully\""));
}
