use std::time::Duration as StdDuration;

use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::gocompat::Duration;
use crate::pttbbs::bbs::UUserID;
use crate::testutil::block_on;

fn sysop() -> UUserID {
    "SYSOP".into()
}

#[test]
fn test_set_2fa() {
    let t = go_test!("TestSet2FA");
    let _state = setup_test();

    for sleep_seconds in [0, 0, 5] {
        t.run_async("", async {
            tokio::time::sleep(StdDuration::from_secs(sleep_seconds)).await;
            // The Go test swaps the e-mail address and the token too.
            set_2fa(&sysop(), "123456", "", Duration::from_secs(1))
                .await
                .unwrap();
        });
    }
}

#[test]
fn test_get_2fa() {
    let t = go_test!("TestGet2FA");
    let _state = setup_test();
    block_on(async {
        set_2fa(&sysop(), "test@ptt.test", "123456", Duration::from_secs(1))
            .await
            .unwrap();
    });

    t.run_async("", async {
        let got = get_2fa(&sysop()).await.unwrap().unwrap();
        assert_eq!(got.token, "123456");
    });
    t.run_async("", async {
        assert!(get_2fa(&"SYSOP2".into()).await.is_err());
    });
}

#[test]
fn test_delete_2fa() {
    let _t = go_test!("TestDelete2FA");
    let _state = setup_test();
    block_on(async {
        set_2fa(&sysop(), "test@ptt.test", "123456", Duration::from_secs(10))
            .await
            .unwrap();
        get_2fa(&sysop()).await.unwrap();

        delete_2fa(&sysop()).await.unwrap();

        assert!(get_2fa(&sysop()).await.is_err());
    });
}

#[test]
fn test_incr_2fa_attempt() {
    let _t = go_test!("TestIncr2FAAttempt");
    let _state = setup_test();
    let expire = Duration::from_secs(10);
    block_on(async {
        for i in 1..=3 {
            assert_eq!(incr_2fa_attempt(&sysop(), expire).await, Ok(i));
        }

        // set_2fa does not reset the attempt counter.
        set_2fa(&sysop(), "test@ptt.test", "123456", expire)
            .await
            .unwrap();
        assert_eq!(incr_2fa_attempt(&sysop(), expire).await, Ok(4));

        reset_2fa_attempt(&sysop()).await.unwrap();
        assert_eq!(incr_2fa_attempt(&sysop(), expire).await, Ok(1));
    });
}
