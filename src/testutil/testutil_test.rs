use mongodb::bson::{Document, doc};
use redis::AsyncCommands;

use super::fixture::dbcs_var;
use super::*;
use crate::gocompat::Slice;
use crate::types::{DEFAULT_COLOR, Rune};

#[test]
fn subtests_are_named_like_go_names_them() {
    let t = GoTest::new("pkg", "TestX");
    let names = ["", "", "a b", "a b", "a b#01", "tab\t\u{7f}", "x/y"];
    let paths: Vec<String> = names.iter().map(|name| t.unique_path(name)).collect();
    assert_eq!(
        paths,
        [
            "pkg/TestX/#00",
            "pkg/TestX/#01",
            "pkg/TestX/a_b",
            "pkg/TestX/a_b#01",
            "pkg/TestX/a_b#01#01",
            "pkg/TestX/tab_\\x7f",
            "pkg/TestX/x/y",
        ]
    );
    // This is not a Go test, so it must not reach the case log.
    std::mem::forget(t);
}

#[test]
fn the_exported_dbcs_variables_keep_all_fields() {
    let filename: String = dbcs_var("test0", "testFilename0");
    assert_eq!(filename, "M.1607202239.A.30D");

    let content: Slice<Slice<Option<Rune>>> = dbcs_var("test0", "testContent0Big5");
    let sysop = b"\xa7@\xaa\xcc: SYSOP () \xac\xdd\xaaO: WhoAmI";
    let expected = Rune {
        big5: sysop[..].into(),
        dbcs: sysop[..].into(),
        color0: DEFAULT_COLOR,
        color1: DEFAULT_COLOR,
        ..Rune::default()
    };
    assert_eq!(content[0][0], Some(expected));
    assert!(content[3].is_empty() && !content[3].is_nil());
}

#[test]
#[should_panic(expected = "refusing to empty the Mongo database devptt")]
fn a_mongo_database_that_is_not_for_tests_is_refused() {
    Databases::new("devptt".to_string(), 1);
}

#[test]
#[should_panic(expected = "refusing to empty Redis DB 0")]
fn the_default_redis_db_is_refused() {
    Databases::new("devptt_test_1".to_string(), 0);
}

#[test]
fn the_databases_of_the_run_are_empty_and_writable() {
    let _serial = serial();
    block_on(async {
        let uri = format!("mongodb://{MONGO_ADDRESS}");
        let mongo = mongodb::Client::with_uri_str(uri).await.unwrap();
        let collection = mongo
            .database(mongo_dbname())
            .collection::<Document>("testutil");
        assert_eq!(collection.count_documents(doc! {}).await.unwrap(), 0);
        collection.insert_one(doc! {"a": 1}).await.unwrap();
        assert_eq!(collection.count_documents(doc! {}).await.unwrap(), 1);
        collection.drop().await.unwrap();

        let url = format!("redis://{REDIS_ADDRESS}/{}", redis_db());
        let redis = redis::Client::open(url).unwrap();
        let mut connection = redis.get_multiplexed_async_connection().await.unwrap();
        let old: Option<String> = connection.get("testutil").await.unwrap();
        assert_eq!(old, None);
        let () = connection.set("testutil", "x").await.unwrap();
        let removed: i64 = connection.del("testutil").await.unwrap();
        assert_eq!(removed, 1);
    });
}
