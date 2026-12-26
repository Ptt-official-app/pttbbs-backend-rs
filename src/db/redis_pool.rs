//! The connections of a Redis client, with the pool rules of go-redis v8.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, Once, PoisonError, Weak};
use std::time::{Duration, Instant};

use redis::aio::MultiplexedConnection;
use redis::{AsyncConnectionConfig, Cmd, ErrorKind, FromRedisValue, RedisResult};
use tokio::sync::oneshot;
use tokio::time::{sleep, timeout};

use super::REDIS_TIMEOUT_MILLI_TS;
use super::deadline::timeout_of;

// The defaults of go-redis v8.
const DIAL_TIMEOUT: Duration = Duration::from_secs(5);
const READ_TIMEOUT: Duration = Duration::from_secs(3);

/// How long connecting may go on after the command that needed the connection was given up.
/// Attempts that never end, e.g. while the network is down, must not use up the pool for long.
const UNWANTED_DIAL_TIMEOUT: Duration = Duration::from_secs(1);

/// The part of `redis.Options` about the pool and the timeouts.
pub(super) struct Limits {
    pub(super) size: usize,
    pub(super) dial_timeout: Duration,
    pub(super) read_timeout: Duration,
    /// How long a command waits while all connections are in use.
    pub(super) wait_timeout: Duration,
    pub(super) idle_timeout: Duration,
    pub(super) idle_check_interval: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        let cpus = std::thread::available_parallelism().map_or(1, usize::from);
        Limits {
            size: 10 * cpus,
            dial_timeout: DIAL_TIMEOUT,
            read_timeout: READ_TIMEOUT,
            wait_timeout: READ_TIMEOUT + Duration::from_secs(1),
            idle_timeout: Duration::from_secs(5 * 60),
            idle_check_interval: Duration::from_secs(60),
        }
    }
}

pub(super) struct Pool {
    client: redis::Client,
    limits: Limits,
    state: Mutex<State>,
    idle_check: Once,
}

struct State {
    /// The one used last is at the end.
    idle: Vec<IdleConnection>,
    free_turns: usize,
    /// The one that has waited longest is at the front. Empty while there are free turns.
    waiting: VecDeque<Waiter>,
}

struct Waiter {
    since: Instant,
    turn: oneshot::Sender<Turn>,
}

struct IdleConnection {
    connection: MultiplexedConnection,
    since: Instant,
}

/// Held while a connection is being opened or used. A connection is only opened when none is idle, so
/// there are never more connections than turns.
struct Turn(Arc<Pool>);

impl Drop for Turn {
    fn drop(&mut self) {
        let mut state = self.0.lock();
        match state.next_waiter() {
            Some(waiter) => {
                drop(state);
                let _ = waiter.turn.send(Turn(Arc::clone(&self.0)));
            }
            None => state.free_turns += 1,
        }
    }
}

impl State {
    /// Whoever has waited longest, like in Go, unless most of its time is over.
    ///
    /// Under a load that is too high, all commands would otherwise get their connection shortly
    /// before their deadline, fail, and close the connection. The late ones are left to their
    /// deadline, so that those behind them can succeed.
    fn next_waiter(&mut self) -> Option<Waiter> {
        while self.waiting.front()?.turn.is_closed() {
            self.waiting.pop_front();
        }
        let deadline = timeout_of(REDIS_TIMEOUT_MILLI_TS.get());
        if self.waiting.front()?.since.elapsed() < deadline * 4 / 5 {
            return self.waiting.pop_front();
        }
        let now = Instant::now();
        let first_with_time = self
            .waiting
            .partition_point(|waiter| now - waiter.since >= deadline / 2);
        self.waiting
            .remove(first_with_time)
            .or_else(|| self.waiting.pop_back())
    }
}

impl Pool {
    pub(super) fn new(client: redis::Client, limits: Limits) -> Arc<Self> {
        Arc::new(Pool {
            client,
            state: Mutex::new(State {
                idle: Vec::new(),
                free_turns: limits.size,
                waiting: VecDeque::new(),
            }),
            limits,
            idle_check: Once::new(),
        })
    }

    #[cfg(test)]
    pub(super) fn db(&self) -> i64 {
        self.client.get_connection_info().redis_settings().db()
    }

    pub(super) async fn get(self: &Arc<Self>) -> RedisResult<PooledConnection> {
        let turn = self.wait_turn().await?;
        match self.pop_idle() {
            Some(connection) => Ok(PooledConnection {
                connection: Some(connection),
                turn,
            }),
            None => self.dial(turn).await,
        }
    }

    async fn wait_turn(self: &Arc<Self>) -> RedisResult<Turn> {
        let turn = {
            let mut state = self.lock();
            if state.free_turns > 0 {
                state.free_turns -= 1;
                return Ok(Turn(Arc::clone(self)));
            }
            let (turn, receiver) = oneshot::channel();
            let since = Instant::now();
            state.waiting.push_back(Waiter { since, turn });
            receiver
        };
        match timeout(self.limits.wait_timeout, turn).await {
            Ok(Ok(turn)) => Ok(turn),
            _ => Err((ErrorKind::Client, "redis: connection pool timeout").into()),
        }
    }

    /// Connects in a task of its own. When this future is dropped at a deadline, the connection
    /// still becomes idle for the next command. Otherwise a network that needs most of the deadline
    /// for a new connection would never get one.
    async fn dial(self: &Arc<Self>, turn: Turn) -> RedisResult<PooledConnection> {
        self.idle_check.call_once(|| {
            tokio::spawn(close_stale_connections(Arc::downgrade(self)));
        });
        let (mut requester, connection) = oneshot::channel();
        let pool = Arc::clone(self);
        tokio::spawn(async move {
            let config = AsyncConnectionConfig::new()
                .set_connection_timeout(Some(pool.limits.dial_timeout))
                .set_response_timeout(Some(pool.limits.read_timeout));
            let dialed = tokio::select! {
                dialed = pool.client.get_multiplexed_async_connection_with_config(&config) => dialed,
                () = async {
                    requester.closed().await;
                    sleep(UNWANTED_DIAL_TIMEOUT).await;
                } => return,
            };
            let connection = dialed.map(|connection| PooledConnection {
                connection: Some(connection),
                turn,
            });
            // Without a requester, dropping the connection returns it to the pool.
            let _ = requester.send(connection);
        });
        connection
            .await
            .map_err(|_| (ErrorKind::Io, "connecting to Redis was aborted"))?
    }

    fn pop_idle(&self) -> Option<MultiplexedConnection> {
        let idle = &mut self.lock().idle;
        let last = idle.pop()?;
        if last.since.elapsed() < self.limits.idle_timeout {
            return Some(last.connection);
        }
        // The others have been idle even longer.
        idle.clear();
        None
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Ends when the client is gone.
async fn close_stale_connections(pool: Weak<Pool>) {
    while let Some(pool) = pool.upgrade() {
        let limits = &pool.limits;
        pool.lock()
            .idle
            .retain(|idle| idle.since.elapsed() < limits.idle_timeout);
        let interval = limits.idle_check_interval;
        drop(pool);
        sleep(interval).await;
    }
}

/// A connection that only one command uses at a time, so that no answer can reach another one.
/// It goes back to the pool when it is dropped, but is closed if a command on it failed or was
/// dropped before its answer: the answer may still come.
pub(super) struct PooledConnection {
    connection: Option<MultiplexedConnection>,
    turn: Turn,
}

impl PooledConnection {
    pub(super) async fn query<T: FromRedisValue>(mut self, command: &Cmd) -> RedisResult<T> {
        let mut connection = self.connection.take().expect("set until it is used");
        let result = command.query_async(&mut connection).await;
        let is_usable = match &result {
            Ok(_) => true,
            Err(error) => error.code().is_some_and(|code| code != "READONLY"),
        };
        if is_usable {
            self.connection = Some(connection);
        }
        result
    }
}

impl Drop for PooledConnection {
    fn drop(&mut self) {
        if let Some(connection) = self.connection.take() {
            // The turn is released after this, so that whoever gets it finds the connection.
            self.turn.0.lock().idle.push(IdleConnection {
                connection,
                since: Instant::now(),
            });
        }
    }
}
