//! How the Redis client behaves on a slow or unreliable network, against a fake server whose
//! answers the test controls.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration as StdDuration;

use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, watch};
use tokio::task::JoinSet;
use tokio::time::{Instant, sleep, sleep_until};

use super::redis_pool::Limits;
use super::testinit::set_is_test;
use super::*;
use crate::gocompat::Duration;
use crate::gocompat::error::Result;
use crate::testutil::{block_on, serial, spawn};

/// The server does not answer it, nor what comes after it on the same connection.
const HANGING_KEY: &str = "hanging";

/// Every key has the value `value_of(key)`.
struct FakeRedis {
    address: String,
    accepted: Arc<AtomicUsize>,
    closed: Arc<AtomicUsize>,
    is_paused: watch::Sender<bool>,
}

impl FakeRedis {
    async fn start(round_trip: StdDuration) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let accepted = Arc::new(AtomicUsize::new(0));
        let (is_paused, paused) = watch::channel(false);
        let closed = Arc::new(AtomicUsize::new(0));
        let (accepting, closing) = (Arc::clone(&accepted), Arc::clone(&closed));
        spawn(async move {
            while let Ok((client, _)) = listener.accept().await {
                accepting.fetch_add(1, Ordering::SeqCst);
                let (closing, paused) = (Arc::clone(&closing), paused.clone());
                spawn(async move {
                    serve(client, round_trip, paused).await;
                    closing.fetch_add(1, Ordering::SeqCst);
                });
            }
        });
        FakeRedis {
            address,
            accepted,
            closed,
            is_paused,
        }
    }

    fn client(&self) -> RedisClient {
        RedisClient::new(&self.address, 0)
    }

    fn client_with(&self, limits: Limits) -> RedisClient {
        RedisClient::with_limits(&self.address, 0, limits)
    }

    fn accepted(&self) -> usize {
        self.accepted.load(Ordering::SeqCst)
    }

    fn closed(&self) -> usize {
        self.closed.load(Ordering::SeqCst)
    }

    /// Holds back all answers until `resume`.
    fn pause(&self) {
        self.is_paused.send_replace(true);
    }

    fn resume(&self) {
        self.is_paused.send_replace(false);
    }
}

fn value_of(key: &str) -> String {
    format!("value of {key}")
}

struct Answer {
    due: Instant,
    text: String,
}

async fn serve(client: TcpStream, round_trip: StdDuration, paused: watch::Receiver<bool>) {
    let (from_client, to_client) = client.into_split();
    let (answers, queue) = mpsc::unbounded_channel();
    spawn(send_answers(to_client, queue, paused));

    let mut from_client = BufReader::new(from_client);
    // On this machine connecting takes no time, unlike on a network with this round trip.
    let connected = Instant::now() + round_trip;
    let mut is_hanging = false;
    while let Some(command) = read_command(&mut from_client).await {
        is_hanging |= command.iter().any(|argument| argument == HANGING_KEY);
        if is_hanging {
            continue;
        }
        let text = match (command[0].to_lowercase().as_str(), command.get(1)) {
            ("get", Some(key)) => {
                let value = value_of(key);
                format!("${}\r\n{value}\r\n", value.len())
            }
            _ => "+OK\r\n".to_string(),
        };
        let due = Instant::now().max(connected) + round_trip;
        if answers.send(Answer { due, text }).is_err() {
            return;
        }
    }
}

async fn send_answers(
    mut to_client: OwnedWriteHalf,
    mut queue: mpsc::UnboundedReceiver<Answer>,
    mut paused: watch::Receiver<bool>,
) {
    while let Some(answer) = queue.recv().await {
        sleep_until(answer.due).await;
        if paused.wait_for(|is_paused| !is_paused).await.is_err()
            || to_client.write_all(answer.text.as_bytes()).await.is_err()
        {
            return;
        }
    }
}

async fn read_command(from: &mut BufReader<OwnedReadHalf>) -> Option<Vec<String>> {
    let count = read_length(from, '*').await?;
    let mut command = Vec::new();
    for _ in 0..count {
        let length = read_length(from, '$').await?;
        let mut argument = vec![0; length + "\r\n".len()];
        from.read_exact(&mut argument).await.ok()?;
        argument.truncate(length);
        command.push(String::from_utf8(argument).unwrap());
    }
    Some(command)
}

async fn read_length(from: &mut BufReader<OwnedReadHalf>, prefix: char) -> Option<usize> {
    let mut line = String::new();
    from.read_line(&mut line).await.ok()?;
    line.strip_prefix(prefix)?.trim_end().parse().ok()
}

/// Lasts until the state of `set_is_test` is dropped.
fn set_redis_timeout(milliseconds: i64) {
    REDIS_TIMEOUT_MILLI_TS.set(Duration(milliseconds));
}

fn milliseconds(count: u64) -> StdDuration {
    StdDuration::from_millis(count)
}

/// Asks for a key every 20 ms, and returns how many of the requests failed.
async fn count_failures(rdb: &RedisClient, requests: usize) -> usize {
    let results = ask_steadily(rdb, requests).await.join_all().await;
    results.iter().filter(|result| result.is_err()).count()
}

async fn ask_steadily(rdb: &RedisClient, requests: usize) -> JoinSet<Result<String>> {
    let mut running = JoinSet::new();
    for i in 0..requests {
        let rdb = rdb.clone();
        running.spawn(async move { rdb_get(&rdb, &i.to_string()).await });
        sleep(milliseconds(20)).await;
    }
    running
}

#[test]
fn redis_works_again_after_a_short_pause() {
    let _serial = serial();
    let _state = set_is_test();
    set_redis_timeout(500);
    block_on(async {
        let server = FakeRedis::start(milliseconds(100)).await;
        let rdb = server.client();
        assert_eq!(count_failures(&rdb, 10).await, 0);

        server.pause();
        let during_pause = ask_steadily(&rdb, 75).await;
        server.resume();
        // These may still meet the connections of requests that are about to time out.
        let after_pause = ask_steadily(&rdb, 25).await;

        assert_eq!(count_failures(&rdb, 60).await, 0);
        let during_pause = during_pause.join_all().await;
        assert!(during_pause.contains(&Err(ERR_DEADLINE_EXCEEDED)));
        after_pause.join_all().await;
    });
}

#[test]
fn a_command_that_hangs_does_not_delay_the_others() {
    let _serial = serial();
    let _state = set_is_test();
    block_on(async {
        let server = FakeRedis::start(StdDuration::ZERO).await;
        let rdb = server.client();
        rdb_get(&rdb, "first").await.unwrap();
        let hanging = rdb.clone();
        let hanging = spawn(async move { rdb_get(&hanging, HANGING_KEY).await });
        for _ in 0..3 {
            assert_eq!(count_failures(&rdb, 20).await, 0);
        }
        assert_eq!(hanging.await.unwrap(), Err(ERR_DEADLINE_EXCEEDED));
    });
}

#[test]
fn a_new_connection_takes_one_round_trip() {
    let _serial = serial();
    let _state = set_is_test();
    set_redis_timeout(3000);
    block_on(async {
        // The first command needs two round trips, one of them to connect.
        let server = FakeRedis::start(milliseconds(1300)).await;
        let rdb = server.client();
        for _ in 0..2 {
            assert_eq!(count_failures(&rdb, 3).await, 0);
        }
    });
}

#[test]
fn an_answer_reaches_only_the_command_it_belongs_to() {
    let _serial = serial();
    let _state = set_is_test();
    block_on(async {
        let server = FakeRedis::start(milliseconds(5)).await;
        let rdb = server.client();
        let mut running = JoinSet::new();
        for i in 0..20 {
            let rdb = rdb.clone();
            running.spawn(async move {
                let mut given_up = 0;
                for j in 0..50 {
                    let key = format!("{i}-{j}");
                    let patience = milliseconds(rand::random_range(0..12));
                    match tokio::time::timeout(patience, rdb_get(&rdb, &key)).await {
                        Ok(value) => assert_eq!(value, Ok(value_of(&key))),
                        Err(_) => given_up += 1,
                    }
                }
                given_up
            });
        }
        let given_up: usize = running.join_all().await.iter().sum();
        assert!(given_up > 0);

        for i in 0..20 {
            let key = i.to_string();
            assert_eq!(rdb_get(&rdb, &key).await, Ok(value_of(&key)));
        }
    });
}

async fn wait_until(is_done: impl Fn() -> bool) {
    let deadline = Instant::now() + milliseconds(10_000);
    while !is_done() {
        assert!(Instant::now() < deadline, "it did not happen");
        sleep(milliseconds(5)).await;
    }
}

#[test]
fn a_connection_that_is_ready_after_its_command_gave_up_is_used_by_the_next_one() {
    let _serial = serial();
    let _state = set_is_test();
    block_on(async {
        let server = FakeRedis::start(StdDuration::ZERO).await;
        // The command that selects the DB is part of connecting. The second command cannot connect
        // on its own, because the pool has only one connection.
        let limits = Limits {
            size: 1,
            ..Limits::default()
        };
        let rdb = RedisClient::with_limits(&server.address, 1, limits);
        server.pause();
        let given_up = tokio::time::timeout(milliseconds(50), rdb_get(&rdb, "a")).await;
        assert!(given_up.is_err());
        // Long enough to see that connecting goes on without the command.
        sleep(milliseconds(100)).await;
        server.resume();
        assert_eq!(rdb_get(&rdb, "b").await, Ok(value_of("b")));
        assert_eq!(server.accepted(), 1);
    });
}

#[test]
fn commands_wait_for_one_of_a_limited_number_of_connections() {
    let _serial = serial();
    let _state = set_is_test();
    set_redis_timeout(10_000);
    block_on(async {
        let server = FakeRedis::start(milliseconds(1)).await;
        let rdb = server.client_with(Limits {
            size: 2,
            ..Limits::default()
        });
        let mut running = JoinSet::new();
        for i in 0..50 {
            let rdb = rdb.clone();
            running.spawn(async move { rdb_get(&rdb, &i.to_string()).await });
        }
        assert!(running.join_all().await.iter().all(|r| r.is_ok()));
        assert_eq!(server.accepted(), 2);
    });
}

/// Which of two commands gets the only connection first. "a" waits for it before "b" does.
async fn first_of_two(before_b: StdDuration, before_release: StdDuration) -> &'static str {
    let server = FakeRedis::start(StdDuration::ZERO).await;
    let rdb = server.client_with(Limits {
        size: 1,
        ..Limits::default()
    });
    let hanging = rdb.clone();
    let hanging = spawn(async move {
        let _: redis::RedisResult<()> = hanging.query(redis::cmd("get").arg(HANGING_KEY)).await;
    });
    wait_until(|| server.accepted() == 1).await;

    let (answered, mut first) = mpsc::unbounded_channel();
    for (key, delay) in [("a", before_b), ("b", before_release)] {
        let (rdb, answered) = (rdb.clone(), answered.clone());
        spawn(async move {
            if rdb_get(&rdb, key).await.is_ok() {
                answered.send(key).unwrap();
            }
        });
        sleep(delay).await;
    }
    hanging.abort();
    first.recv().await.unwrap()
}

#[test]
fn the_command_that_has_waited_longest_gets_the_next_connection() {
    let _serial = serial();
    let _state = set_is_test();
    set_redis_timeout(10_000);
    let first = block_on(first_of_two(milliseconds(50), milliseconds(50)));
    assert_eq!(first, "a");
}

#[test]
fn a_command_that_has_time_left_goes_before_one_that_has_not() {
    let _serial = serial();
    let _state = set_is_test();
    let first = block_on(first_of_two(milliseconds(600), milliseconds(250)));
    assert_eq!(first, "b");
}

#[test]
fn a_command_that_waits_too_long_for_a_connection_fails() {
    let _serial = serial();
    let _state = set_is_test();
    set_redis_timeout(10_000);
    block_on(async {
        let server = FakeRedis::start(StdDuration::ZERO).await;
        let rdb = server.client_with(Limits {
            size: 1,
            wait_timeout: milliseconds(50),
            ..Limits::default()
        });
        let hanging = rdb.clone();
        let hanging = spawn(async move { rdb_get(&hanging, HANGING_KEY).await });
        wait_until(|| server.accepted() == 1).await;

        let refused = rdb_get(&rdb, "a").await.unwrap_err().to_string();
        assert!(
            refused.contains("redis: connection pool timeout"),
            "{refused}"
        );

        // Giving up a command closes its connection and makes room for another one.
        hanging.abort();
        wait_until(|| server.closed() == 1).await;
        assert_eq!(rdb_get(&rdb, "a").await, Ok(value_of("a")));
        assert_eq!(server.accepted(), 2);
    });
}

#[test]
fn a_connection_that_is_idle_for_long_is_closed() {
    let _serial = serial();
    let _state = set_is_test();
    block_on(async {
        let server = FakeRedis::start(StdDuration::ZERO).await;
        let rdb = server.client_with(Limits {
            idle_timeout: milliseconds(50),
            idle_check_interval: milliseconds(10),
            ..Limits::default()
        });
        rdb_get(&rdb, "a").await.unwrap();
        wait_until(|| server.closed() == 1).await;
    });
}

#[test]
fn a_connection_that_was_idle_for_long_is_not_used() {
    let _serial = serial();
    let _state = set_is_test();
    block_on(async {
        let server = FakeRedis::start(StdDuration::ZERO).await;
        let rdb = server.client_with(Limits {
            idle_timeout: milliseconds(50),
            ..Limits::default()
        });
        rdb_get(&rdb, "a").await.unwrap();
        sleep(milliseconds(60)).await;
        assert_eq!(rdb_get(&rdb, "b").await, Ok(value_of("b")));
        assert_eq!(server.accepted(), 2);
    });
}

#[test]
fn a_command_without_a_timeout_waits_longer_than_the_setting() {
    let _serial = serial();
    let _state = set_is_test();
    set_redis_timeout(50);
    block_on(async {
        let server = FakeRedis::start(milliseconds(150)).await;
        let rdb = server.client();
        assert_eq!(rdb_get(&rdb, "a").await, Err(ERR_DEADLINE_EXCEEDED));
        let value = rdb_get_without_timeout(&rdb, "a").await;
        assert_eq!(value.as_deref(), Ok("value of a"));
        let result = rdb_set_without_timeout(&rdb, "a", "b", Duration::SECOND).await;
        assert_eq!(result, Ok(()));
    });
}

#[test]
fn a_command_without_a_timeout_gives_up_after_four_unanswered_attempts() {
    let _serial = serial();
    let _state = set_is_test();
    block_on(async {
        let server = FakeRedis::start(StdDuration::ZERO).await;
        let rdb = server.client_with(Limits {
            read_timeout: milliseconds(50),
            ..Limits::default()
        });
        assert!(rdb_get_without_timeout(&rdb, HANGING_KEY).await.is_err());
        assert_eq!(server.accepted(), 4);
        let set = rdb_set_without_timeout(&rdb, HANGING_KEY, "", Duration::SECOND);
        assert!(set.await.is_err());
        assert_eq!(server.accepted(), 8);
    });
}

#[test]
fn a_command_without_a_timeout_gives_up_when_it_cannot_connect() {
    let _serial = serial();
    let _state = set_is_test();
    block_on(async {
        let server = FakeRedis::start(StdDuration::ZERO).await;
        let limits = Limits {
            dial_timeout: milliseconds(50),
            ..Limits::default()
        };
        // Selecting the DB is part of connecting.
        let rdb = RedisClient::with_limits(&server.address, 1, limits);
        server.pause();
        assert!(rdb_get_without_timeout(&rdb, "a").await.is_err());
        assert_eq!(server.accepted(), 4);
    });
}

#[test]
fn a_command_without_a_timeout_does_not_wait_forever_for_a_connection() {
    let _serial = serial();
    let _state = set_is_test();
    block_on(async {
        let server = FakeRedis::start(StdDuration::ZERO).await;
        let rdb = server.client_with(Limits {
            size: 1,
            wait_timeout: milliseconds(50),
            ..Limits::default()
        });
        let hanging = rdb.clone();
        let hanging = spawn(async move { rdb_get_without_timeout(&hanging, HANGING_KEY).await });
        wait_until(|| server.accepted() == 1).await;
        let refused = rdb_get_without_timeout(&rdb, "a").await;
        let refused = refused.unwrap_err().to_string();
        assert!(
            refused.contains("redis: connection pool timeout"),
            "{refused}"
        );
        hanging.abort();
    });
}
