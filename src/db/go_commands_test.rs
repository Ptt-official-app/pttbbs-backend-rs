use std::sync::{Arc, Mutex};

use mongodb::bson::{Document, doc};
use mongodb::event::EventHandler;
use mongodb::event::command::CommandEvent;
use mongodb::options::ClientOptions;
use redis::Script;

use super::rdb::{RDB_DEL_IF_EQUAL_SCRIPT, RDB_INCR_WITH_EXPIRE_SCRIPT};
use super::*;
use crate::gocompat::error::Result;
use crate::gocompat::{Map, Slice};
use crate::testutil::{MONGO_ADDRESS, block_on, fixture, mongo_dbname, serial};
use crate::{bson_m, go_struct};

go_struct! {
    #[derive(Debug, Clone)]
    struct Stored {
        name: String => Name bson: "name";
        count: isize => Count bson: "count";
        omitted: String => Omitted bson: "omitted,omitempty";
        nil: Slice<String> => Nil bson: "nil";
        empty: Slice<String> => Empty bson: "empty";
    }
}

type Sent = Arc<Mutex<Vec<Document>>>;

async fn connect(sent: &Sent) -> Client {
    let mut options = ClientOptions::parse(format!("mongodb://{MONGO_ADDRESS}"))
        .await
        .unwrap();
    let sent = Arc::clone(sent);
    options.command_event_handler = Some(EventHandler::callback(move |event| {
        if let CommandEvent::Started(event) = event {
            sent.lock().unwrap().push(without_session(event.command));
        }
    }));
    Client::with_options(options, mongo_dbname()).await.unwrap()
}

/// Removes what differs between two runs, like the exporter in `tools/db`, or between the drivers.
fn without_session(command: Document) -> Document {
    command
        .into_iter()
        .filter(|(key, _)| !["lsid", "$clusterTime", "$db"].contains(&key.as_str()))
        .map(|(key, value)| match key.as_str() {
            "txnNumber" => (key, true.into()),
            // The server takes any integer type.
            "maxTimeMS" => (key, value.as_i32().map_or(value, |ms| i64::from(ms).into())),
            _ => (key, value),
        })
        .collect()
}

/// The text shows the order of the keys, which does not count when documents are compared. After
/// the name of the command, the server does not care about the order of its options.
fn text(command: &Document) -> String {
    let mut options: Vec<_> = command.iter().skip(1).collect();
    options.sort_by_key(|(key, _)| key.as_str());
    format!("{:?} {options:?}", command.iter().next())
}

fn assert_same_commands(name: &str, got: &[Document], expected: &Document) {
    let expected = expected.get_array(name).unwrap().iter();
    let expected: Vec<String> = expected
        .map(|command| text(command.as_document().unwrap()))
        .collect();
    let got: Vec<String> = got.iter().map(text).collect();
    assert_eq!(got, expected, "{name}");
}

#[test]
fn every_operation_sends_the_command_of_go() {
    let _serial = serial();
    let expected = fixture::document("db/commands.json");
    let sent = Sent::default();
    let done: Mutex<Vec<&str>> = Mutex::default();
    let check = |name: &'static str, result: Result<()>| {
        result.unwrap_or_else(|e| panic!("{name}: {e}"));
        let got = std::mem::take(&mut *sent.lock().unwrap());
        assert_same_commands(name, &got, &expected);
        done.lock().unwrap().push(name);
    };

    block_on(async {
        let client = connect(&sent).await;
        let c = client.collection("documents");
        sent.lock().unwrap().clear();

        let filter = bson_m! { "name" => "a".to_string() };
        let update = Stored {
            name: "a".to_string(),
            count: 1,
            empty: vec![].into(),
            ..Default::default()
        };
        let other = Stored {
            name: "b".to_string(),
            ..Default::default()
        };
        let operators = bson_m! { "$unset" => bson_m! { "count" => true } };
        let pairs = [
            UpdatePair::new(&filter, &update),
            UpdatePair::new(&bson_m! { "name" => "b".to_string() }, &other),
        ];
        let operator_pairs = [UpdatePair::new(&filter, &operators)];
        let project: Map<String, bool> = [("name".to_string(), true)].into_iter().collect();

        let r = c.create_only(&filter, &update).await;
        check("CreateOnly", r.map(drop));
        let r = c.update_one_only(&filter, &update).await;
        check("UpdateOneOnly", r.map(drop));
        let r = c.update_one_only_no_set(&filter, &operators).await;
        check("UpdateOneOnlyNoSet", r.map(drop));
        let r = c.find_one_and_update(&filter, &update, false).await;
        check("FindOneAndUpdate old", r.map(drop));
        let r = c.find_one_and_update(&filter, &update, true).await;
        check("FindOneAndUpdate new", r.map(drop));
        let r = c
            .find_one_and_update_no_set(&filter, &operators, false)
            .await;
        check("FindOneAndUpdateNoSet old", r.map(drop));
        let r = c
            .find_one_and_update_no_set(&filter, &operators, true)
            .await;
        check("FindOneAndUpdateNoSet new", r.map(drop));
        let r = c.update_many_only(&filter, &update).await;
        check("UpdateManyOnly", r.map(drop));
        let r = c.update_many_only_no_set(&filter, &operators).await;
        check("UpdateManyOnlyNoSet", r.map(drop));
        let r = c.update(&filter, &update).await;
        check("Update", r.map(drop));
        let r = c.bulk_create_only(&pairs).await;
        check("BulkCreateOnly", r.map(drop));
        let r = c.bulk_update_one_only(&pairs).await;
        check("BulkUpdateOneOnly", r.map(drop));
        let r = c.bulk_update_one_only_no_set(&operator_pairs).await;
        check("BulkUpdateOneOnlyNoSet", r.map(drop));
        let r = c.bulk_update(&pairs).await;
        check("BulkUpdate", r.map(drop));

        let r = c.find::<Stored>(&filter, 0, None, None).await;
        check("Find", r.map(drop));
        let sort = doc! { "name": 1, "count": -1 };
        let r = c
            .find::<Stored>(&filter, 3, Some(&project), Some(sort))
            .await;
        check("Find with options", r.map(drop));
        let r = c.count(&filter, 0).await;
        check("Count", r.map(drop));
        let r = c.count(&filter, 5).await;
        check("Count with limit", r.map(drop));
        let r = c.find_one::<Stored>(&filter, None).await;
        check("FindOne", r.map(drop));
        let r = c.find_one::<Stored>(&filter, Some(&project)).await;
        check("FindOne with projection", r.map(drop));

        let total = bson_m! { "$sum" => "$count".to_string() };
        let group = bson_m! { "_id" => "$name".to_string(), "total" => total };
        let r = c.aggregate(&filter, &group).await;
        check("Aggregate", r.map(drop));
        check("Remove", c.remove(&filter).await);
        let keys = doc! { "name": 1, "count": 1 };
        check("CreateIndex", c.create_index(keys, None).await);
        let keys = doc! { "name": 1 };
        check("CreateUniqueIndex", c.create_unique_index(keys).await);
    });

    let expected: Vec<&String> = expected.keys().collect();
    assert_eq!(*done.lock().unwrap(), expected);
}

#[test]
fn the_lua_scripts_are_those_of_go() {
    let expected = fixture::document("db/scripts.json");
    for (name, script) in [
        ("RDB_DEL_IF_EQUAL_SCRIPT", RDB_DEL_IF_EQUAL_SCRIPT),
        ("RDB_INCR_WITH_EXPIRE_SCRIPT", RDB_INCR_WITH_EXPIRE_SCRIPT),
    ] {
        let hash = expected.get_str(name).unwrap();
        assert_eq!(Script::new(script).get_hash(), hash, "{name}");
    }
}
