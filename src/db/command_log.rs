//! What the backend has MongoDB execute. The profiler of the server is not reliable enough for the
//! tests: it leaves out an operation when it does not get its lock within a millisecond.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use mongodb::bson::{Document, doc};
use mongodb::event::EventHandler;
use mongodb::event::command::CommandEvent;

use crate::testutil::mongo_dbname;

/// The server refuses a filter such as `{$in: null}` with this code, before it executes anything.
const BAD_VALUE: i32 = 2;

#[derive(Default)]
struct Log {
    /// By the id of the request.
    sent: HashMap<i32, Vec<Document>>,
    executed: Vec<Document>,
}

/// `None` while nobody asks for it.
static LOG: Mutex<Option<Log>> = Mutex::new(None);

fn log() -> MutexGuard<'static, Option<Log>> {
    LOG.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Listens to every client of the backend.
pub(super) fn handler() -> EventHandler<CommandEvent> {
    EventHandler::callback(|event| {
        let mut log = log();
        let Some(log) = log.as_mut() else {
            return;
        };
        match event {
            CommandEvent::Started(event) if event.db == mongo_dbname() => {
                log.sent.insert(event.request_id, operations(event.command));
            }
            CommandEvent::Succeeded(event) => {
                let sent = log.sent.remove(&event.request_id).unwrap_or_default();
                let executed = without_refused(sent, &event.reply);
                log.executed.extend(executed);
            }
            // The profiler also has a query that ends with an error.
            CommandEvent::Failed(event) => {
                let sent = log.sent.remove(&event.request_id).unwrap_or_default();
                log.executed.extend(sent);
            }
            _ => {}
        }
    })
}

fn without_refused(mut operations: Vec<Document>, reply: &Document) -> Vec<Document> {
    let errors = reply.get_array("writeErrors").into_iter().flatten().rev();
    for error in errors.map(|error| error.as_document().unwrap()) {
        if error.get_i32("code").unwrap() == BAD_VALUE {
            operations.remove(error.get_i32("index").unwrap() as usize);
        }
    }
    operations
}

/// The entries of the profiler for a command, with the fields that the tests compare. Inserts and
/// further pages of a query are not in the fixtures.
fn operations(command: Document) -> Vec<Document> {
    let (name, collection) = command.iter().next().unwrap();
    let entry =
        |op: &str, command: Document| doc! { "op": op, "ns": collection, "command": command };
    let statements = |op: &str, statements: &str, defaults: &Document| {
        let statements = command.get_array(statements).unwrap().iter();
        statements
            .map(|statement| {
                let mut statement_with_defaults = defaults.clone();
                statement_with_defaults.extend(statement.as_document().unwrap().clone());
                entry(op, statement_with_defaults)
            })
            .collect()
    };
    match name.as_str() {
        "insert" | "getMore" => vec![],
        "update" => statements(
            "update",
            "updates",
            &doc! { "multi": false, "upsert": false },
        ),
        "delete" => statements("remove", "deletes", &doc! {}),
        "find" => vec![entry("query", command.clone())],
        _ => vec![entry("command", command.clone())],
    }
}

/// Records until it is dropped. The caller holds `testutil::serial()`.
#[must_use = "the recording ends when this is dropped"]
pub struct Recording;

impl Recording {
    pub fn start() -> Self {
        *log() = Some(Log::default());
        Recording
    }

    /// The operations since the last call, as `{op, ns, command}`.
    pub fn take(&self) -> Vec<Document> {
        std::mem::take(&mut log().as_mut().unwrap().executed)
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        *log() = None;
    }
}
