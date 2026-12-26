//! What MongoDB executes for both versions, from the profiler of the server. The profiler can leave out
//! an operation, so `db::command_log` is better where only the Rust version runs.

use mongodb::Database;
use mongodb::bson::{Document, doc};

use crate::schema::go_article_commands_test::{normalized, text};
use crate::testutil::{block_on, mongo_database};

/// Records what MongoDB executes until it is dropped.
pub(super) struct Profile;

impl Profile {
    pub(super) fn start() -> Self {
        block_on(async { set_profiling_level(&mongo_database().await, 2).await });
        Profile
    }
}

impl Drop for Profile {
    fn drop(&mut self) {
        block_on(async { take_profile(&mongo_database().await, 0).await });
    }
}

async fn set_profiling_level(database: &Database, level: i32) {
    let command = doc! { "profile": level };
    database.run_command(command).await.unwrap();
}

/// What MongoDB has executed since the last call.
pub(super) async fn take_profile(database: &Database, next_level: i32) -> Vec<String> {
    set_profiling_level(database, 0).await;
    let profile = database.collection::<Document>("system.profile");
    let filter = doc! {
        "op": { "$in": ["query", "update", "remove", "command"] },
        "command.profile": { "$exists": false },
    };
    let mut cursor = profile.find(filter).await.unwrap();
    let mut executed = Vec::new();
    while cursor.advance().await.unwrap() {
        let entry = cursor.deserialize_current().unwrap();
        let (_, collection) = entry.get_str("ns").unwrap().split_once('.').unwrap();
        executed.push(text(&doc! {
            "op": entry.get_str("op").unwrap(),
            "ns": collection,
            "command": normalized(entry.get_document("command").unwrap().clone()),
        }));
    }
    // Dropping takes longer than all the rest.
    if !executed.is_empty() {
        profile.drop().await.unwrap();
    }
    set_profiling_level(database, next_level).await;
    executed
}
