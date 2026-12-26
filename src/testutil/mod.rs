//! What the ported Go tests need: the case log read by `scripts/test-parity`, serialization of
//! tests that share state, one async runtime, and the databases given by `scripts/test-env`.

use std::collections::HashMap;
use std::error::Error;
use std::fs::OpenOptions;
use std::future::Future;
use std::io::Write;
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

use tokio::runtime::Runtime;
use tokio::task::JoinHandle;

use crate::gocompat::strconv::is_print;

pub mod allocated;
pub mod config;
pub mod fixture;
#[cfg(feature = "go-compat")]
pub mod go_server;
pub mod http_server;
pub mod raw_http;
mod testutil_test;

const CASE_LOG_ENV: &str = "PTTBBS_TEST_CASE_LOG";
const MONGO_DBNAME_ENV: &str = "PTTBBS_TEST_MONGO_DBNAME";
const REDIS_DB_ENV: &str = "PTTBBS_TEST_REDIS_DB";

pub const MONGO_ADDRESS: &str = "127.0.0.1:27017";
pub const REDIS_ADDRESS: &str = "127.0.0.1:6379";

/// A Go test function. It is logged when the value is dropped without a panic, and each subtest
/// when its closure returns, so a failed case never counts as run.
pub struct GoTest {
    path: String,
    used_names: Mutex<HashMap<String, usize>>,
}

/// Starts a ported Go test: `let t = go_test!("TestLogin");`. The package comes from the module.
#[macro_export]
macro_rules! go_test {
    ($name:literal) => {
        $crate::testutil::GoTest::new($crate::gocompat::package_name(module_path!()), $name)
    };
}

impl GoTest {
    pub fn new(package: &str, name: &str) -> Self {
        GoTest {
            path: format!("{package}/{name}"),
            used_names: Mutex::default(),
        }
    }

    /// `t.Run(name, ...)`. Pass the Go name unchanged; it is renamed like Go does (`#00`, `_`).
    pub fn run<R>(&self, name: &str, body: impl FnOnce() -> R) -> R {
        let path = self.unique_path(name);
        eprintln!("=== RUN   {path}");
        let result = body();
        log_case(&path);
        result
    }

    /// `t.Run` for an async body, on the shared runtime.
    pub fn run_async<R>(&self, name: &str, body: impl Future<Output = R>) -> R {
        self.run(name, || block_on(body))
    }

    /// `testing.matcher.unique`.
    fn unique_path(&self, name: &str) -> String {
        let base = format!("{}/{}", self.path, rewrite(name));
        let mut used = self
            .used_names
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        loop {
            let count = used.entry(base.clone()).or_default();
            let index = *count;
            *count += 1;
            if index == 0 && !name.is_empty() {
                let is_taken_by_a_duplicate = base.rsplit_once('#').is_some_and(|(prefix, n)| {
                    let n: usize = n.parse().unwrap_or(usize::MAX);
                    used.get(prefix).is_some_and(|count| n < *count)
                });
                if is_taken_by_a_duplicate {
                    continue;
                }
                return base;
            }
            let numbered = format!("{base}#{index:02}");
            if !used.contains_key(&numbered) {
                return numbered;
            }
        }
    }
}

impl Drop for GoTest {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            log_case(&self.path);
        }
    }
}

fn rewrite(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_whitespace() {
            out.push('_');
        } else if is_print(c) {
            out.push(c);
        } else {
            out.push_str(crate::gocompat::strconv::quote(&c.to_string()).trim_matches('"'));
        }
    }
    out
}

fn log_case(path: &str) {
    let Ok(file) = std::env::var(CASE_LOG_ENV) else {
        return;
    };
    let mut log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)
        .unwrap();
    // One write per line, so that parallel tests cannot mix their lines.
    log.write_all(format!("{path}\n").as_bytes()).unwrap();
}

static SERIAL: Mutex<()> = Mutex::new(());

/// Hold the guard for the whole test when it uses a database, the queue or global config.
/// The `SetIsTest` ports take it already.
pub fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(PoisonError::into_inner)
}

static RUNTIME: LazyLock<Runtime> = LazyLock::new(|| Runtime::new().unwrap());

/// Runs a future on the one runtime of the test process. Database clients are tied to the
/// runtime they were created on, so `#[tokio::test]` would break the shared ones.
pub fn block_on<F: Future>(future: F) -> F::Output {
    RUNTIME.block_on(future)
}

/// Runs a fake server on the runtime of [`block_on`].
pub fn spawn<F>(server: F) -> JoinHandle<F::Output>
where
    F: Future<Output: Send> + Send + 'static,
{
    RUNTIME.spawn(server)
}

struct Databases {
    mongo_dbname: String,
    redis_db: i64,
}

impl Databases {
    /// Only takes databases that `scripts/test-env` gives out, because they are emptied.
    fn new(mongo_dbname: String, redis_db: i64) -> Self {
        assert!(
            mongo_dbname.starts_with("devptt_test_"),
            "refusing to empty the Mongo database {mongo_dbname}"
        );
        assert_ne!(redis_db, 0, "refusing to empty Redis DB 0");
        Databases {
            mongo_dbname,
            redis_db,
        }
    }
}

/// Emptied before the first use, because a run that was killed leaves its data behind. An error is
/// kept, so that each test that needs the databases names the reason.
static DATABASES: LazyLock<Result<Databases, String>> = LazyLock::new(|| {
    let databases = Databases::new(
        test_env(MONGO_DBNAME_ENV),
        test_env(REDIS_DB_ENV).parse().unwrap(),
    );
    // In a thread of its own, since the first use may be inside `block_on`, which cannot nest.
    let emptied = std::thread::scope(|scope| {
        let cleaning = scope.spawn(|| block_on(empty_databases(&databases)));
        cleaning.join().unwrap()
    });
    match emptied {
        Ok(()) => Ok(databases),
        Err(error) => Err(error.to_string()),
    }
});

fn databases() -> &'static Databases {
    match &*DATABASES {
        Ok(databases) => databases,
        Err(error) => panic!("the databases of the run cannot be emptied: {error}"),
    }
}

async fn empty_databases(databases: &Databases) -> Result<(), Box<dyn Error + Send + Sync>> {
    let mongo = mongodb::Client::with_uri_str(format!("mongodb://{MONGO_ADDRESS}")).await?;
    let mongo = mongo.database(&databases.mongo_dbname);
    mongo.drop().await.map_err(|e| format!("MongoDB: {e}"))?;

    let redis = redis::Client::open(format!("redis://{REDIS_ADDRESS}/{}", databases.redis_db))?;
    let connected = redis.get_multiplexed_async_connection().await;
    let mut connection = connected.map_err(|e| format!("Redis: {e}"))?;
    let flushed = redis::cmd("FLUSHDB").query_async(&mut connection).await;
    flushed.map_err(|e| format!("Redis: {e}").into())
}

/// Starts a future that is given up before it ends, as a server does when the client goes away.
pub async fn poll_once_and_drop(future: impl Future) {
    let mut future = std::pin::pin!(future);
    let is_pending = std::future::poll_fn(|context| {
        std::task::Poll::Ready(future.as_mut().poll(context).is_pending())
    });
    assert!(is_pending.await, "the future ended at once");
}

/// For something that another task does.
pub async fn wait_until(condition: impl AsyncFn() -> bool) {
    for _ in 0..200 {
        if condition().await {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    panic!("it did not happen");
}

/// The Mongo database that belongs to this test run. It is empty at the start.
pub fn mongo_dbname() -> &'static str {
    &databases().mongo_dbname
}

/// The Redis DB number that belongs to this test run. It is empty at the start.
pub fn redis_db() -> i64 {
    databases().redis_db
}

/// Direct access to the Mongo database of the run, to see what the backend stored.
pub async fn mongo_database() -> mongodb::Database {
    let dbname = mongo_dbname();
    let mongo = mongodb::Client::with_uri_str(format!("mongodb://{MONGO_ADDRESS}"))
        .await
        .unwrap();
    mongo.database(dbname)
}

/// Direct access to the Redis DB of the run, to see what the backend stored.
pub async fn redis_connection() -> redis::aio::MultiplexedConnection {
    let address = format!("redis://{REDIS_ADDRESS}/{}", redis_db());
    let redis = redis::Client::open(address).unwrap();
    redis.get_multiplexed_async_connection().await.unwrap()
}

fn test_env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| {
        panic!("{name} is not set: run the database tests through scripts/test-env")
    })
}
