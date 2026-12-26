use std::time::Duration as StdDuration;

use super::testinit::set_is_test;
use super::*;
use crate::go_test;
use crate::gocompat::Duration;
use crate::testutil::{REDIS_ADDRESS, block_on, redis_db, serial};

fn test_client() -> RedisClient {
    RedisClient::new(REDIS_ADDRESS, redis_db())
}

async fn pttl(rdb: &RedisClient, key: &str) -> i64 {
    rdb.query(redis::cmd("PTTL").arg(key)).await.unwrap()
}

#[test]
fn test_rdb_get() {
    let t = go_test!("TestRDBGet");
    let _serial = serial();
    let _test = set_is_test();
    let rdb = test_client();

    let cases = [
        ("test-key", "test-value", Ok(())),
        ("test-key2", "test-value2", Ok(())),
        ("test-key2", "test-value2", Err(ERR_RDB_ALREADY_EXISTS)),
    ];
    for (key, value, expected) in cases {
        t.run_async("", async {
            let result = rdb_set_nx(&rdb, key, value, Duration::SECOND).await;
            assert_eq!(result, expected);
            if expected.is_ok() {
                assert_eq!(rdb_get(&rdb, key).await.unwrap(), value);
            }
        });
    }
    for key in ["test-key", "test-key2"] {
        block_on(rdb_del(&rdb, key)).unwrap();
    }
}

#[test]
fn test_rdb_del() {
    let t = go_test!("TestRDBDel");
    let _serial = serial();
    let _test = set_is_test();
    let rdb = test_client();

    t.run_async("", async {
        let (key, value) = ("test-del", "test-del-value");
        rdb_set_nx(&rdb, key, value, Duration::SECOND)
            .await
            .unwrap();
        assert_eq!(rdb_get(&rdb, key).await.unwrap(), value);
        rdb_del(&rdb, key).await.unwrap();
        assert_eq!(rdb_get(&rdb, key).await, Err(ERR_REDIS_NIL));
    });
}

#[test]
fn test_rdb_sadd_expire() {
    let _t = go_test!("TestRDBSAddExpire");
    let _serial = serial();
    let _test = set_is_test();
    let rdb = test_client();
    let key = "test-sadd-expire";

    block_on(async {
        let expire = Duration::from_secs(10);
        rdb_sadd(&rdb, key, "member", expire).await.unwrap();
        let ttl = pttl(&rdb, key).await;
        assert!((1..=10_000).contains(&ttl), "{ttl}");

        let duplicate = rdb_sadd(&rdb, key, "member", expire).await;
        assert_eq!(duplicate, Err(ERR_RDB_ALREADY_EXISTS));
        rdb_del(&rdb, key).await.unwrap();
    });
}

#[test]
fn test_rdb_incr_with_expire() {
    let _t = go_test!("TestRDBIncrWithExpire");
    let _serial = serial();
    let _test = set_is_test();
    let rdb = test_client();
    let key = "test-incr";

    block_on(async {
        for i in 1..=3 {
            let got = rdb_incr_with_expire(&rdb, key, Duration::SECOND).await;
            assert_eq!(got, Ok(i));
        }
        tokio::time::sleep(StdDuration::from_millis(1500)).await;
        let got = rdb_incr_with_expire(&rdb, key, Duration::SECOND).await;
        assert_eq!(got, Ok(1));
        rdb_del(&rdb, key).await.unwrap();
    });
}

#[test]
fn test_rdb_incr_with_expire_restore_missing_ttl() {
    let _t = go_test!("TestRDBIncrWithExpire_restoreMissingTTL");
    let _serial = serial();
    let _test = set_is_test();
    let rdb = test_client();
    let key = "test-incr-no-ttl";

    block_on(async {
        // a counter left without TTL (e.g. EXPIRE failed after INCR).
        let () = rdb
            .query(redis::cmd("SET").arg(key).arg("2"))
            .await
            .unwrap();

        let expire = Duration::from_secs(10);
        assert_eq!(rdb_incr_with_expire(&rdb, key, expire).await, Ok(3));
        let ttl = pttl(&rdb, key).await;
        assert!(ttl > 0, "{ttl}");

        // an existing TTL is not extended.
        tokio::time::sleep(StdDuration::from_millis(200)).await;
        rdb_incr_with_expire(&rdb, key, expire).await.unwrap();
        let ttl2 = pttl(&rdb, key).await;
        assert!(ttl2 < ttl, "{ttl2} {ttl}");
        rdb_del(&rdb, key).await.unwrap();
    });
}

#[test]
fn adding_a_member_that_a_set_already_has_starts_its_lifetime_again() {
    let _serial = serial();
    let _test = set_is_test();
    let rdb = test_client();
    let key = "set-lifetime";
    block_on(async {
        let (short, long) = (Duration::from_secs(10), Duration::from_secs(100));
        rdb_sadd(&rdb, key, "member", short).await.unwrap();
        let duplicate = rdb_sadd(&rdb, key, "member", long).await;
        assert_eq!(duplicate, Err(ERR_RDB_ALREADY_EXISTS));
        let ttl = pttl(&rdb, key).await;
        assert!((10_001..=100_000).contains(&ttl), "{ttl}");
        rdb_del(&rdb, key).await.unwrap();
    });
}

#[test]
fn a_lifetime_is_kept_in_milliseconds_and_never_zero() {
    let _serial = serial();
    let _test = set_is_test();
    let rdb = test_client();
    let key = "lifetime";
    block_on(async {
        let ninety_and_a_half_seconds = Duration(90_500_000_000);
        rdb_set(&rdb, key, "a", ninety_and_a_half_seconds)
            .await
            .unwrap();
        assert!((90_001..=90_500).contains(&pttl(&rdb, key).await));

        // Zero keeps the lifetime of the key.
        rdb_set(&rdb, key, "b", Duration(0)).await.unwrap();
        assert!((80_000..=90_500).contains(&pttl(&rdb, key).await));
        rdb_del(&rdb, key).await.unwrap();

        rdb_set_nx(&rdb, key, "c", Duration(0)).await.unwrap();
        assert_eq!(pttl(&rdb, key).await, -1);
        rdb_del(&rdb, key).await.unwrap();

        rdb_set_nx(&rdb, key, "d", Duration(1)).await.unwrap();
        tokio::time::sleep(StdDuration::from_millis(5)).await;
        assert_eq!(pttl(&rdb, key).await, -2);
    });
}

#[test]
fn a_value_set_without_a_timeout_has_the_given_lifetime() {
    let _serial = serial();
    let _test = set_is_test();
    let rdb = test_client();
    let key = "set-without-timeout";
    block_on(async {
        let ten_minutes = Duration::from_secs(600);
        rdb_set_without_timeout(&rdb, key, "-12", ten_minutes)
            .await
            .unwrap();
        assert!((590_000..=600_000).contains(&pttl(&rdb, key).await));
        let stored: Vec<u8> = rdb.query(redis::cmd("GET").arg(key)).await.unwrap();
        assert_eq!(stored, b"-12");
        let got = rdb_get_without_timeout(&rdb, key).await;
        assert_eq!(got.as_deref(), Ok("-12"));

        // `redis.KeepTTL`
        rdb_set_without_timeout(&rdb, key, "a", Duration(-1))
            .await
            .unwrap();
        assert!((590_000..=600_000).contains(&pttl(&rdb, key).await));

        // Unlike in `rdb_set`, zero removes the lifetime.
        rdb_set_without_timeout(&rdb, key, "b", Duration(0))
            .await
            .unwrap();
        assert_eq!(pttl(&rdb, key).await, -1);
        rdb_del(&rdb, key).await.unwrap();
    });
}

#[test]
fn commands_without_a_timeout_return_the_errors_of_redis() {
    let _serial = serial();
    let _test = set_is_test();
    let rdb = test_client();
    let key = "without-timeout-errors";
    block_on(async {
        assert_eq!(rdb_get_without_timeout(&rdb, key).await, Err(ERR_REDIS_NIL));
        rdb_sadd(&rdb, key, "member", Duration::SECOND)
            .await
            .unwrap();
        let error = rdb_get_without_timeout(&rdb, key).await.unwrap_err();
        assert_eq!(
            error.to_string(),
            "WRONGTYPE Operation against a key holding the wrong kind of value"
        );
        rdb_del(&rdb, key).await.unwrap();
    });
}
