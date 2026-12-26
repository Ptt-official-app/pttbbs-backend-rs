//! Compares what [`process_comment_queue`] does to the database with the Go version, from
//! `tools/export-fixtures queue`. It reads the file in `QUEUE_CASES` instead when that is set.

use std::collections::BTreeMap;

use mongodb::Database;
use mongodb::bson::{Document, RawArray, RawDocument, RawDocumentBuf, doc};

use super::{CommentQueue, process_comment_queue};
use crate::gocompat::bson::elements;
use crate::testutil::{block_on, mongo_database};
use crate::types::NanoTS;
use crate::{db, schema, types};

const CASES_ENV: &str = "QUEUE_CASES";
const FIXTURE: &str = "tests/fixtures/queue/cases.bson";

/// The type and the BSON of each field. MongoDB does not always store the fields that an upsert takes
/// from its filter in the same order.
type Fields = BTreeMap<String, (u8, Vec<u8>)>;

fn fields(document: &RawDocument) -> Fields {
    let fields = elements(document.as_bytes()).unwrap().map(Result::unwrap);
    fields
        .map(|(key, value)| (key.to_string(), (value.element_type, value.data.to_vec())))
        .collect()
}

/// What a step did: its error, the operations of MongoDB, and the documents after it.
#[derive(PartialEq)]
struct Outcome {
    error: String,
    executed: Vec<String>,
    comments: Vec<Fields>,
    articles: Vec<Fields>,
}

impl std::fmt::Debug for Outcome {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "error: {}\nexecuted: {:?}", self.error, self.executed)?;
        for document in self.comments.iter().chain(&self.articles) {
            writeln!(f, "  a document:")?;
            for (key, (_, value)) in document {
                writeln!(f, "    {key}: {}", value.escape_ascii())?;
            }
        }
        Ok(())
    }
}

fn documents(array: &RawArray) -> impl Iterator<Item = &RawDocument> {
    array
        .into_iter()
        .map(|each| each.unwrap().as_document().unwrap())
}

fn expected_outcome(step: &RawDocument) -> Outcome {
    let stored = |name| {
        let array = step.get_array(name);
        array.map_or(Vec::new(), |array| documents(array).map(fields).collect())
    };
    let executed = step.get_array("executed").map(|array| {
        let entries = array.into_iter();
        entries
            .map(|each| each.unwrap().as_str().unwrap().to_string())
            .collect()
    });
    Outcome {
        error: step.get_str("error").unwrap().to_string(),
        executed: executed.unwrap_or_default(),
        comments: stored("stored_comments"),
        articles: stored("stored_articles"),
    }
}

async fn run(database: &Database, command: Document) {
    database.run_command(command).await.unwrap();
}

async fn stored(database: &Database, collection: &str) -> Vec<Fields> {
    let collection = database.collection::<RawDocumentBuf>(collection);
    let find = collection.find(doc! {}).projection(doc! { "_id": 0 });
    let mut cursor = find.sort(doc! { "cid": 1 }).await.unwrap();
    let mut documents = Vec::new();
    while cursor.advance().await.unwrap() {
        documents.push(fields(cursor.current()));
    }
    documents
}

async fn take_executed(database: &Database) -> Vec<String> {
    let profile = database.collection::<Document>("system.profile");
    let filter = doc! {
        "op": { "$in": ["insert", "query", "update", "remove", "command"] },
        "command.profile": { "$exists": false },
    };
    let mut cursor = profile.find(filter).await.unwrap();
    let mut executed = Vec::new();
    while cursor.advance().await.unwrap() {
        let entry = cursor.current();
        let (_, collection) = entry.get_str("ns").unwrap().split_once('.').unwrap();
        executed.push(format!("{} {collection}", entry.get_str("op").unwrap()));
    }
    profile.drop().await.unwrap();
    executed
}

async fn process(database: &Database, step: &RawDocument) -> Outcome {
    if let Ok(setup) = step.get_array("setup") {
        for command in documents(setup) {
            run(database, command.try_into().unwrap()).await;
        }
    }
    let nano_ts = |name| NanoTS(step.get_i64(name).unwrap());
    let q = CommentQueue {
        bboard_id: "1_board".into(),
        article_id: "19bWBI4Z".into(),
        owner_id: "testOwner".into(),
        comment_dbcs: step.get_binary("comments").unwrap().bytes.to_vec().into(),
        article_create_time: NanoTS(1608551120000000000),
        article_mtime: nano_ts("mtime"),
        update_nano_ts: nano_ts("update_nano_ts"),
    };
    run(database, doc! { "profile": 2 }).await;
    let result = process_comment_queue(&q).await;
    run(database, doc! { "profile": 0 }).await;
    Outcome {
        error: result.err().map_or(String::new(), |e| e.to_string()),
        executed: take_executed(database).await,
        comments: stored(database, "comment").await,
        articles: stored(database, "article").await,
    }
}

#[test]
fn processing_comments_does_what_go_does() {
    let _types = types::testinit::set_is_test();
    let _db = db::testinit::set_is_test();
    let _schema = schema::testinit::set_is_test();
    let path = std::env::var(CASES_ENV).unwrap_or_else(|_| FIXTURE.to_string());
    let cases = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));

    block_on(async {
        let database = mongo_database().await;
        let mut rest = cases.as_slice();
        while let Some(length) = rest.first_chunk::<4>() {
            let (scenario, others) = rest.split_at(u32::from_le_bytes(*length) as usize);
            rest = others;
            let scenario = RawDocument::from_bytes(scenario).unwrap();
            let name = scenario.get_str("name").unwrap();
            for (idx, step) in documents(scenario.get_array("steps").unwrap()).enumerate() {
                let expected = expected_outcome(step);
                let got = process(&database, step).await;
                println!(
                    "{name}: {idx}: {:?} {:?}",
                    expected.error, expected.executed
                );
                assert!(
                    got == expected,
                    "{name}: step {idx}\ngot: {got:?}\nexpected: {expected:?}"
                );
            }
            run(&database, doc! { "collMod": "comment", "validator": {} }).await;
            for collection in ["comment", "article"] {
                let collection = database.collection::<Document>(collection);
                collection.delete_many(doc! {}).await.unwrap();
            }
        }
    });
}
