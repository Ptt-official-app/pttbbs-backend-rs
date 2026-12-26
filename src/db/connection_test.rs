//! What happens when a server or the connection to it fails in the middle of an operation.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration as StdDuration;

use mongodb::options::ClientOptions;
use redis::cmd;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinSet;

use super::command::{Failure, run_write};
use super::testinit::set_is_test;
use super::*;
use crate::bson_m;
use crate::go_struct;
use crate::gocompat::bson::write_element;
use crate::gocompat::error::Result;
use crate::gocompat::{Duration, GoString, Slice};
use crate::testutil::{
    MONGO_ADDRESS, REDIS_ADDRESS, block_on, mongo_dbname, redis_connection, redis_db, serial, spawn,
};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    struct Counter {
        name: GoString => Name bson: "name";
        count: isize => Count bson: "count";
    }
}

/// What the proxy does with the answer to a command on the collection it watches.
#[derive(Clone, Copy, PartialEq)]
enum Fault {
    LoseAnswer,
    DelayAnswer(StdDuration),
}

/// Stands between the driver and MongoDB, so that an answer can be lost after the server has done
/// the work.
struct Proxy {
    port: u16,
    remaining_faults: Arc<AtomicUsize>,
}

impl Proxy {
    async fn start(collection: &'static str, fault: Fault) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let remaining_faults = Arc::new(AtomicUsize::new(0));
        let remaining = Arc::clone(&remaining_faults);
        spawn(async move {
            while let Ok((client, _)) = listener.accept().await {
                let server = TcpStream::connect(MONGO_ADDRESS).await.unwrap();
                let (from_client, to_client) = client.into_split();
                let (from_server, to_server) = server.into_split();
                let is_faulty = Arc::new(AtomicBool::new(false));
                spawn(forward_commands(
                    from_client,
                    to_server,
                    collection,
                    Arc::clone(&remaining),
                    Arc::clone(&is_faulty),
                ));
                spawn(forward_answers(
                    from_server,
                    to_client,
                    port,
                    fault,
                    is_faulty,
                ));
            }
        });
        Proxy {
            port,
            remaining_faults,
        }
    }

    async fn client(&self) -> Client {
        Client::new("mongodb", "127.0.0.1", self.port as isize, mongo_dbname())
            .await
            .unwrap()
    }

    fn fail_next(&self, count: usize) {
        self.remaining_faults.store(count, Ordering::SeqCst);
    }

    fn remaining(&self) -> usize {
        self.remaining_faults.load(Ordering::SeqCst)
    }
}

async fn read_message(from: &mut OwnedReadHalf) -> Option<Vec<u8>> {
    let mut message = vec![0; 4];
    from.read_exact(&mut message).await.ok()?;
    let length = i32::from_le_bytes(message[..4].try_into().unwrap()) as usize;
    message.resize(length, 0);
    from.read_exact(&mut message[4..]).await.ok()?;
    Some(message)
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

async fn forward_commands(
    mut from: OwnedReadHalf,
    mut to: OwnedWriteHalf,
    collection: &str,
    remaining: Arc<AtomicUsize>,
    is_faulty: Arc<AtomicBool>,
) {
    while let Some(message) = read_message(&mut from).await {
        if find(&message, collection.as_bytes()).is_some() {
            let taken =
                remaining.try_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1));
            is_faulty.store(taken.is_ok(), Ordering::SeqCst);
        }
        if to.write_all(&message).await.is_err() {
            return;
        }
    }
}

async fn forward_answers(
    mut from: OwnedReadHalf,
    mut to: OwnedWriteHalf,
    port: u16,
    fault: Fault,
    is_faulty: Arc<AtomicBool>,
) {
    // The server tells the driver its own address, which would lead it past the proxy.
    let server_port = MONGO_ADDRESS.rsplit(':').next().unwrap();
    let server_port = format!(":{server_port}\0");
    let proxy_port = format!(":{port}\0");
    assert_eq!(proxy_port.len(), server_port.len());
    while let Some(mut message) = read_message(&mut from).await {
        while let Some(at) = find(&message, server_port.as_bytes()) {
            message[at..at + proxy_port.len()].copy_from_slice(proxy_port.as_bytes());
        }
        if is_faulty.swap(false, Ordering::SeqCst) {
            match fault {
                Fault::LoseAnswer => return,
                Fault::DelayAnswer(delay) => tokio::time::sleep(delay).await,
            }
        }
        if to.write_all(&message).await.is_err() {
            return;
        }
    }
}

/// Puts back the timeout when it is dropped, also when the test fails.
#[must_use]
struct ShortTimeout(Duration);

fn set_timeout(timeout: Duration) -> ShortTimeout {
    ShortTimeout(TIMEOUT_MILLI_TS.replace(timeout))
}

impl Drop for ShortTimeout {
    fn drop(&mut self) {
        TIMEOUT_MILLI_TS.set(self.0);
    }
}

fn named(name: &str) -> M {
    bson_m! { "name" => name.to_string() }
}

fn increment() -> M {
    bson_m! { "$inc" => bson_m! { "count" => 1isize } }
}

async fn count_of(c: &Collection, name: &str) -> isize {
    let found: Counter = c.find_one(&named(name), None).await.unwrap();
    found.count
}

#[test]
fn a_write_whose_answer_is_lost_is_done_once() {
    let _serial = serial();
    block_on(async {
        let proxy = Proxy::start("lost_answer", Fault::LoseAnswer).await;
        let c = proxy.client().await.collection("lost_answer");
        for name in ["one", "found", "bulk", "many"] {
            let new = Counter {
                name: name.into(),
                count: 0,
            };
            c.create_only(&named(name), &new).await.unwrap();
        }

        proxy.fail_next(1);
        let r = c.update_one_only_no_set(&named("one"), &increment()).await;
        assert_eq!(r.unwrap().modified_count, 1);
        assert_eq!(proxy.remaining(), 0);
        assert_eq!(count_of(&c, "one").await, 1);

        proxy.fail_next(1);
        let r = c
            .find_one_and_update_no_set(&named("found"), &increment(), true)
            .await;
        let found: Counter = r.unwrap().decode().unwrap();
        assert_eq!(found.count, 1);
        assert_eq!(proxy.remaining(), 0);
        assert_eq!(count_of(&c, "found").await, 1);

        proxy.fail_next(1);
        let pairs = [UpdatePair::new(&named("bulk"), &increment())];
        let r = c.bulk_update_one_only_no_set(&pairs).await;
        assert_eq!(r.unwrap().modified_count, 1);
        assert_eq!(proxy.remaining(), 0);
        assert_eq!(count_of(&c, "bulk").await, 1);

        // MongoDB cannot recognize a second update of many documents, so there is none.
        proxy.fail_next(1);
        let r = c
            .update_many_only_no_set(&named("many"), &increment())
            .await;
        assert!(r.is_err());
        assert_eq!(count_of(&c, "many").await, 1);

        // There is only one retry.
        proxy.fail_next(2);
        let r = c.update_one_only_no_set(&named("one"), &increment()).await;
        assert!(r.is_err());
        assert_eq!(proxy.remaining(), 0);
        assert_eq!(count_of(&c, "one").await, 2);

        c.drop().await.unwrap();
    });
}

#[test]
fn a_late_answer_is_a_timeout_and_reaches_no_other_operation() {
    let _serial = serial();
    let _timeout = set_timeout(Duration(10_000));
    block_on(async {
        let delay = Fault::DelayAnswer(StdDuration::from_millis(600));
        let proxy = Proxy::start("late_answer", delay).await;
        let c = proxy.client().await.collection("late_answer");
        for name in ["a", "b"] {
            let new = Counter {
                name: name.into(),
                count: 0,
            };
            c.create_only(&named(name), &new).await.unwrap();
        }

        proxy.fail_next(1);
        let short_timeout = set_timeout(Duration(300));
        let late = c.find_one::<Counter>(&named("a"), None).await;
        assert_eq!(late, Err(ERR_DEADLINE_EXCEEDED));
        drop(short_timeout);

        for _ in 0..20 {
            let found: Counter = c.find_one(&named("b"), None).await.unwrap();
            assert_eq!(found.name, *"b");
            tokio::time::sleep(StdDuration::from_millis(25)).await;
        }

        c.drop().await.unwrap();
    });
}

#[test]
fn operations_that_time_out_do_not_disturb_the_others() {
    let _serial = serial();
    let c = block_on(async {
        let client = Client::new("mongodb", "127.0.0.1", 27017, mongo_dbname()).await;
        let c = client.unwrap().collection("short_timeouts");
        for count in 0..50 {
            let new = Counter {
                name: count.to_string().into(),
                count,
            };
            c.create_only(&named(&count.to_string()), &new)
                .await
                .unwrap();
        }
        c
    });
    let read_all = || {
        block_on(async {
            let mut reads = JoinSet::new();
            for i in 0..1000 {
                let c = c.clone();
                let expected = i % 50;
                reads.spawn(async move {
                    let found: Result<Counter> =
                        c.find_one(&named(&expected.to_string()), None).await;
                    found.map(|found| assert_eq!(found.count, expected))
                });
            }
            let results = reads.join_all().await;
            results.iter().filter(|result| result.is_err()).count()
        })
    };

    let timeout = set_timeout(Duration(10));
    let timed_out = read_all();
    drop(timeout);
    assert!(timed_out > 0, "the timeout is too long for this test");

    assert_eq!(read_all(), 0);
    block_on(c.drop()).unwrap();
}

#[test]
fn a_write_succeeds_when_others_end_while_it_is_encoded() {
    let _serial = serial();
    block_on(async {
        let client = Client::new("mongodb", "127.0.0.1", 27017, mongo_dbname()).await;
        let client = client.unwrap();
        let c = client.collection("encoded_slowly");
        // The driver gives the session of a write that has ended to the next one.
        let write_another = || {
            std::thread::scope(|scope| {
                let write = || block_on(c.update_one_only_no_set(&named("other"), &increment()));
                scope.spawn(write).join().unwrap().unwrap();
            });
        };
        for _ in 0..5 {
            let written = run_write(&client, true, |out| {
                write_another();
                write_element(out, b"insert", &"encoded_slowly".to_string())?;
                write_element(out, b"documents", &Slice::from(vec![named("large")]))
            });
            written.await.map_err(Failure::into_error).unwrap();
        }
        c.drop().await.unwrap();
    });
}

#[test]
fn a_single_server_gets_writes_without_a_number() {
    let _serial = serial();
    block_on(async {
        let mut options = ClientOptions::parse(format!("mongodb://{MONGO_ADDRESS}"))
            .await
            .unwrap();
        options.direct_connection = Some(true);
        let client = Client::with_options(options, mongo_dbname()).await.unwrap();
        assert!(!client.has_retryable_writes());

        let c = client.collection("single_server");
        let new = Counter::default();
        let r = c.create_only(&named("a"), &new).await.unwrap();
        assert_eq!(r.upserted_count, 1);
        c.drop().await.unwrap();
    });
}

#[test]
fn text_that_is_not_utf8_is_stored_as_it_is() {
    let _serial = serial();
    block_on(async {
        let client = Client::new("mongodb", "127.0.0.1", 27017, mongo_dbname()).await;
        let c = client.unwrap().collection("not_utf8");
        let name = GoString::from(b"cut \xe6\xb8".to_vec());
        let new = Counter { name, count: 1 };
        let filter = bson_m! { "count" => 1isize };
        c.create_only(&filter, &bson_m! { "name" => new.name })
            .await
            .unwrap();

        let found: Counter = c.find_one(&filter, None).await.unwrap();
        assert_eq!(found, new);
        c.drop().await.unwrap();
    });
}

fn redis() -> RedisClient {
    RedisClient::new(REDIS_ADDRESS, redis_db())
}

#[test]
fn a_redis_address_without_a_host_is_this_machine() {
    let _serial = serial();
    let _state = set_is_test();
    let port = REDIS_ADDRESS.rsplit(':').next().unwrap();
    block_on(async {
        let rdb = RedisClient::new(&format!(":{port}"), redis_db());
        assert_eq!(rdb_get(&rdb, "no such key").await, Err(ERR_REDIS_NIL));
    });
}

#[test]
fn redis_connects_again_after_the_server_closed_the_connection() {
    let _serial = serial();
    let _state = set_is_test();
    block_on(async {
        let rdb = redis();
        rdb_set(&rdb, "closed", "value", Duration::from_secs(10))
            .await
            .unwrap();
        for _ in 0..5 {
            let id: i64 = rdb.query(cmd("client").arg("id")).await.unwrap();
            let killed: i64 = cmd("client")
                .arg(&["kill", "id"])
                .arg(id)
                .query_async(&mut redis_connection().await)
                .await
                .unwrap();
            assert_eq!(killed, 1);
            assert_eq!(rdb_get(&rdb, "closed").await, Ok("value".to_string()));
        }
        rdb_del(&rdb, "closed").await.unwrap();
    });
}

#[test]
fn a_late_answer_of_redis_reaches_no_other_command() {
    let _serial = serial();
    let _state = set_is_test();
    block_on(async {
        let rdb = redis();
        rdb_set(&rdb, "late", "value", Duration::from_secs(10))
            .await
            .unwrap();
        let mut slow = cmd("blpop");
        slow.arg("no such list").arg(0.5);
        let answer = rdb.query::<Option<Vec<String>>>(&slow);
        let late = tokio::time::timeout(StdDuration::from_millis(50), answer).await;
        assert!(late.is_err());

        let start = std::time::Instant::now();
        assert_eq!(rdb_get(&rdb, "late").await, Ok("value".to_string()));
        assert!(start.elapsed() < StdDuration::from_millis(400));
        rdb_del(&rdb, "late").await.unwrap();
    });
}

#[test]
fn redis_that_is_down_is_an_error_within_the_timeout() {
    let _serial = serial();
    let _state = set_is_test();
    block_on(async {
        // Nothing listens on the port of a listener that is gone.
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap().to_string();
        drop(listener);
        let start = std::time::Instant::now();
        assert!(rdb_get(&RedisClient::new(&address, 0), "a").await.is_err());
        assert!(start.elapsed() < StdDuration::from_millis(1500));
    });
}

/// Runs the operation many times at once, from two processes as far as Redis can see.
async fn race<F, Fut, T>(operation: F) -> Vec<T>
where
    F: Fn(RedisClient, usize) -> Fut,
    Fut: Future<Output = T> + Send + 'static,
    T: Send + 'static,
{
    let clients = [redis(), redis()];
    let mut running = JoinSet::new();
    for i in 0..64 {
        running.spawn(operation(clients[i % 2].clone(), i));
    }
    running.join_all().await
}

#[test]
fn only_one_of_many_callers_gets_a_key() {
    let _serial = serial();
    let _state = set_is_test();
    block_on(async {
        for _ in 0..20 {
            let set = race(|rdb, i| async move {
                rdb_set_nx(&rdb, "race", &i.to_string(), Duration::from_secs(10)).await
            });
            let set = set.await;
            assert_eq!(set.iter().filter(|r| r.is_ok()).count(), 1);
            let refused = Err(ERR_RDB_ALREADY_EXISTS);
            assert_eq!(set.iter().filter(|r| **r == refused).count(), 63);

            let deleted = race(|rdb, _| async move { rdb_del_existing(&rdb, "race").await }).await;
            assert_eq!(deleted.iter().filter(|r| **r == Ok(true)).count(), 1);
            assert_eq!(deleted.iter().filter(|r| **r == Ok(false)).count(), 63);

            let expire = Duration::from_secs(10);
            let counted = race(move |rdb, _| async move {
                rdb_incr_with_expire(&rdb, "race", expire).await.unwrap()
            });
            let mut counted = counted.await;
            counted.sort();
            assert_eq!(counted, (1..=64).collect::<Vec<i64>>());
            rdb_del(&redis(), "race").await.unwrap();
        }
    });
}
