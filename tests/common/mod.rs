//! What the tests of the programs share.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use mongodb::Database;
use tokio::runtime::Runtime;

pub const TABLE_CONFIG: &str = "\
[pttbbs-backend:types]
BIG5_TO_UTF8 = docs/etc/uao250-b2u.big5.txt
UTF8_TO_BIG5 = docs/etc/uao250-u2b.big5.txt
AMBCJK = docs/etc/ambcjk.big5.txt
[go-pttbbs:types]
BIG5_TO_UTF8 = docs/etc/uao250-b2u.big5.txt
UTF8_TO_BIG5 = docs/etc/uao250-u2b.big5.txt
AMBCJK = docs/etc/ambcjk.big5.txt
";

/// A directory with `test.ini`, in which the programs run.
pub struct WorkDir(pub PathBuf);

impl WorkDir {
    pub fn new(name: &str, config: &str) -> Self {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("{}-{name}", env!("CARGO_CRATE_NAME")));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        // The paths of the templates and tables in the config are relative.
        symlink(
            concat!(env!("CARGO_MANIFEST_DIR"), "/docs"),
            dir.join("docs"),
        )
        .unwrap();
        fs::write(dir.join("test.ini"), format!("{TABLE_CONFIG}{config}")).unwrap();
        WorkDir(dir)
    }
}

/// Held by the tests whose program connects to the database of the run.
static DATABASE: Mutex<()> = Mutex::new(());

pub fn mongo_dbname() -> String {
    let dbname = std::env::var("PTTBBS_TEST_MONGO_DBNAME")
        .expect("PTTBBS_TEST_MONGO_DBNAME is not set: run the tests through scripts/test-env");
    assert!(dbname.starts_with("devptt_test_"));
    dbname
}

/// The empty database of the run, for as long as the guard is held.
pub fn empty_database(runtime: &Runtime) -> (MutexGuard<'static, ()>, Database) {
    let guard = DATABASE.lock().unwrap_or_else(PoisonError::into_inner);
    let database = runtime.block_on(async {
        let mongo = mongodb::Client::with_uri_str("mongodb://127.0.0.1:27017").await;
        let database = mongo.unwrap().database(&mongo_dbname());
        database.drop().await.unwrap();
        database
    });
    (guard, database)
}

pub fn assert_contains(text: &str, part: &str) {
    assert!(text.contains(part), "{part:?} is not in: {text}");
}
