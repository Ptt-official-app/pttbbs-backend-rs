use std::time::{Duration, Instant};

use tokio::sync::watch;
use tokio::time::timeout;

use super::loops_test::*;
use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::gocompat;
use crate::gocompat::error::Error;
use crate::testutil::block_on;

#[test]
fn test_sleep_ctx() {
    let _t = go_test!("Test_sleepCtx");
    block_on(async {
        let (cancel, ctx) = watch::channel(false);
        assert!(sleep_ctx(&ctx, gocompat::Duration(1_000_000)).await);

        cancel.send_replace(true);
        let start = Instant::now();
        assert!(!sleep_ctx(&ctx, gocompat::Duration::from_secs(3600)).await);
        assert!(start.elapsed() < Duration::from_secs(1));
    });
}

#[test]
fn test_run_recovered() {
    let _t = go_test!("Test_runRecovered");
    block_on(async {
        run_recovered("test", async { panic!("boom") }).await;

        let mut called = false;
        let round = async {
            called = true;
            Err(Error::new("e"))
        };
        run_recovered("test", round).await;
        assert!(called);
    });
}

#[test]
fn test_retry_loops_shutdown() {
    let t = go_test!("TestRetryLoops_shutdown");
    let _state = setup_test();

    let loops = [
        USER_VISIT,
        GENERAL_ARTICLES,
        ARTICLE_DETAILS,
        MAN_ARTICLES,
        MAN_ARTICLE_DETAILS,
        POPULAR_BOARDS,
    ];
    for (name, start) in loops {
        t.run_async(name, async {
            let (cancel, ctx) = watch::channel(false);
            let running = tokio::spawn(start(ctx));

            // let the loop enter its sleep, then shut down.
            tokio::time::sleep(Duration::from_millis(500)).await;
            assert!(!running.is_finished());
            cancel.send_replace(true);

            let stopped = timeout(Duration::from_secs(3), running).await;
            let stopped = stopped.expect("the loop stops after ctx is canceled");
            stopped.unwrap().unwrap();
        });
    }
}
