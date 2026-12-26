use super::testinit::setup_test;
use super::*;
use crate::testutil::block_on;

#[test]
fn a_lock_is_held_until_the_work_ends() {
    let _state = setup_test();
    block_on(async {
        let take = || ArticleLock::take("a:board:article".to_string());
        let lock = take().await.unwrap();
        let result = lock.hold_during(async { take().await.is_err() }).await;
        assert!(result, "somebody else got the lock during the work");
        take().await.unwrap();
    });
}

#[test]
fn a_panic_gives_the_lock_back() {
    let _state = setup_test();
    block_on(async {
        let take = || ArticleLock::take("a:board:article".to_string());
        let lock = take().await.unwrap();
        let work = tokio::spawn(lock.hold_during(async { panic!("expected by the test") }));
        let work: std::result::Result<(), _> = work.await;
        assert!(work.unwrap_err().is_panic());
        take().await.unwrap();
    });
}
