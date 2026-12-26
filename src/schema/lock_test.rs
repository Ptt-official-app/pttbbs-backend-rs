use std::time::Duration as StdDuration;

use super::testinit::setup_test;
use super::*;
use crate::db::{self, ERR_DEADLINE_EXCEEDED};
use crate::go_test;
use crate::gocompat::Duration;
use crate::testutil::block_on;

#[test]
fn test_try_lock() {
    let t = go_test!("TestTryLock");
    let _state = setup_test();
    let expire = Duration::from_secs(2);

    let token = t.run_async("", async { try_lock("test1", expire).await.unwrap() });
    t.run_async("", async {
        assert_eq!(
            try_lock("test1", expire).await,
            Err(db::ERR_RDB_ALREADY_EXISTS)
        );
    });
    t.run_async("", async {
        unlock("test1", &token).await.unwrap();
        try_lock("test1", expire).await.unwrap();
    });
    t.run_async("", async {
        try_lock("test2", expire).await.unwrap();
    });
    t.run_async("", async {
        tokio::time::sleep(StdDuration::from_secs(4)).await;
        try_lock("test1", expire).await.unwrap();
    });
}

#[test]
fn test_unlock_not_owner() {
    let _t = go_test!("TestUnlock_notOwner");
    let _state = setup_test();
    let key = "test-unlock-not-owner";
    let ten_seconds = Duration::from_secs(10);
    block_on(async {
        // A holds the lock, it expires, then B acquires it.
        let token_a = try_lock(key, Duration(100_000_000)).await.unwrap();
        tokio::time::sleep(StdDuration::from_millis(200)).await;
        let token_b = try_lock(key, ten_seconds).await.unwrap();
        assert_ne!(token_a, token_b);

        // A's late unlock must not release B's lock.
        unlock(key, &token_a).await.unwrap();
        assert_eq!(
            try_lock(key, ten_seconds).await,
            Err(db::ERR_RDB_ALREADY_EXISTS)
        );

        // the owner can release it.
        unlock(key, &token_b).await.unwrap();
        try_lock(key, ten_seconds).await.unwrap();
    });
}

#[test]
fn a_lock_that_was_taken_too_late_is_an_error() {
    let _state = setup_test();
    REDIS_TIMEOUT_MILLI_TS.set(Duration(0));
    block_on(async {
        let got = try_lock("late", Duration::from_secs(10)).await;
        assert_eq!(got, Err(ERR_DEADLINE_EXCEEDED));
    });
}
