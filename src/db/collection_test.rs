use mongodb::bson::{Bson, doc};
use mongodb::options::IndexOptions;

use super::*;
use crate::gocompat::{Bytes, GoValue, Map, Slice};
use crate::testutil::{block_on, mongo_dbname, serial};
use crate::{bson_m, go_struct, go_test};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    struct TestUpdate {
        test1: String => Test1 bson:"test1";
        test3: bool => Test3 bson:"test3";
    }

    #[derive(Debug, Clone, PartialEq)]
    struct TestUpdateOmitEmpty {
        test1: String => Test1 bson:"test1";
        test3: bool => Test3 bson:"test3,omitempty";
    }

    #[derive(Debug, Clone, PartialEq)]
    struct TestUpdate4 {
        test1: String => Test1 bson:"test1";
        test2: String => Test2 bson:"test2";
        test3: bool => Test3 bson:"test3";
        test4: String => Test4 bson:"test4";
    }

    #[derive(Debug, Clone, PartialEq)]
    struct TestUpdateNumber {
        test1: isize => Test1 bson:"test1";
        test3: bool => Test3 bson:"test3";
    }

    #[derive(Debug, Clone, PartialEq)]
    struct TestFind1 {
        find1: isize => Find1 bson:"test";
        find2: Bytes => Find2 bson:"test4";
        find3: String => Find3 bson:"test5";
        find4: bool => Find4 bson:"test3";
    }

    #[derive(Debug, Clone, PartialEq)]
    struct QueryFind1 {
        find1: isize => Find1 bson:"test";
    }

    struct Empty {
    }
}

fn test_update(test1: &str, test3: bool) -> TestUpdate {
    TestUpdate {
        test1: test1.into(),
        test3,
    }
}

fn number(value: isize) -> M {
    bson_m! { "test" => value }
}

fn text(key: &str, value: &str) -> M {
    bson_m! { key => value.to_string() }
}

/// An empty collection. The tests of this file hold `serial()`, so they can share it.
fn test_collection() -> Collection {
    block_on(async {
        let client = Client::new("mongodb", "localhost", 27017, mongo_dbname())
            .await
            .unwrap();
        let coll = client.collection("test");
        coll.drop().await.unwrap();
        coll
    })
}

fn updated(matched_count: i64, modified_count: i64) -> UpdateResult {
    UpdateResult {
        matched_count,
        modified_count,
        ..UpdateResult::default()
    }
}

fn bulk_updated(matched_count: i64, modified_count: i64, upserted_count: i64) -> BulkWriteResult {
    BulkWriteResult {
        matched_count,
        modified_count,
        upserted_count,
        ..BulkWriteResult::default()
    }
}

/// Go copies the upserted id into the expected value, because the server chooses it.
fn assert_created(mut got: UpdateResult) {
    assert!(got.upserted_id.take().is_some());
    let expected = UpdateResult {
        upserted_count: 1,
        ..UpdateResult::default()
    };
    assert_eq!(got, expected);
}

#[test]
fn test_collection_create_only() {
    let t = go_test!("TestCollection_CreateOnly");
    let _serial = serial();
    let coll = test_collection();
    let filter1 = bson_m! { "test" => 1isize, "test1" => "2".to_string() };
    let update1 = test_update("2", true);

    t.run_async("", async {
        assert_created(coll.create_only(&filter1, &update1).await.unwrap());
    });
    t.run_async("", async {
        let got = coll.create_only(&filter1, &update1).await.unwrap();
        assert_eq!(got, updated(1, 0));
    });
}

/// The two cases that several update-one and update-many operations share in the Go tests.
fn prepare_not_matching_and_matching(coll: &Collection) -> [(M, UpdateResult); 2] {
    let filter0 = bson_m! { "test" => 1isize, "test1" => "4".to_string() };
    block_on(coll.update(&filter0, &test_update("4", false))).unwrap();
    [
        (
            bson_m! { "test" => 1isize, "test1" => "3".to_string() },
            updated(0, 0),
        ),
        (number(1), updated(1, 1)),
    ]
}

#[test]
fn test_collection_update_one_only() {
    let t = go_test!("TestCollection_UpdateOneOnly");
    let _serial = serial();
    let coll = test_collection();
    for (filter, expected) in prepare_not_matching_and_matching(&coll) {
        t.run_async("", async {
            let update = test_update("2", true);
            let got = coll.update_one_only(&filter, &update).await.unwrap();
            assert_eq!(got, expected);
        });
    }
}

#[test]
fn test_collection_update_one_only_no_set() {
    let t = go_test!("TestCollection_UpdateOneOnlyNoSet");
    let _serial = serial();
    let coll = test_collection();
    for (filter, expected) in prepare_not_matching_and_matching(&coll) {
        t.run_async("", async {
            let update = bson_m! { "$set" => test_update("2", true) };
            let got = coll.update_one_only_no_set(&filter, &update).await.unwrap();
            assert_eq!(got, expected);
        });
    }
}

#[test]
fn test_collection_update_many_only() {
    let t = go_test!("TestCollection_UpdateManyOnly");
    let _serial = serial();
    let coll = test_collection();
    for (filter, expected) in prepare_not_matching_and_matching(&coll) {
        t.run_async("", async {
            let update = test_update("2", true);
            let got = coll.update_many_only(&filter, &update).await.unwrap();
            assert_eq!(got, expected);
        });
    }
}

#[test]
fn test_collection_update_many_only_no_set() {
    let t = go_test!("TestCollection_UpdateManyOnlyNoSet");
    let _serial = serial();
    let coll = test_collection();
    for (filter, expected) in prepare_not_matching_and_matching(&coll) {
        t.run_async("", async {
            let update = bson_m! { "$set" => test_update("2", true) };
            let got = coll.update_many_only_no_set(&filter, &update).await;
            assert_eq!(got.unwrap(), expected);
        });
    }
}

#[test]
fn test_collection_update() {
    let t = go_test!("TestCollection_Update");
    let _serial = serial();
    let coll = test_collection();

    t.run_async("", async {
        let filter1 = bson_m! { "test" => 1isize, "test1" => "3".to_string() };
        let update1 = test_update("3", true);
        assert_created(coll.update(&filter1, &update1).await.unwrap());
    });
    t.run_async("", async {
        let update2 = test_update("2", true);
        let got = coll.update(&number(1), &update2).await.unwrap();
        assert_eq!(got, updated(1, 1));
    });
}

#[test]
fn test_collection_update_omit_empty() {
    let t = go_test!("TestCollection_Update_OmitEmpty");
    let _serial = serial();
    let coll = test_collection();
    let filter = text("test1", "3");
    let update1 = TestUpdateOmitEmpty {
        test1: "3".into(),
        test3: true,
    };
    let update2 = TestUpdateOmitEmpty {
        test1: "3".into(),
        test3: false,
    };

    t.run_async("", async {
        assert_created(coll.update(&filter, &update1).await.unwrap());
        let ret: TestUpdateOmitEmpty = coll.find_one(&filter, None).await.unwrap();
        assert_eq!(ret, update1);
    });
    t.run_async("", async {
        let got = coll.update(&filter, &update2).await.unwrap();
        assert_eq!(got, updated(1, 0));
        let ret: TestUpdateOmitEmpty = coll.find_one(&filter, None).await.unwrap();
        assert_eq!(ret, update1);
    });
}

/// Three documents that only differ in `test`.
fn fill_with_three(coll: &Collection) {
    let update0 = TestUpdate4 {
        test1: "300".into(),
        test2: "12".into(),
        test3: true,
        test4: "14".into(),
    };
    block_on(async {
        for i in 0..3 {
            coll.update(&number(i), &update0).await.unwrap();
        }
    });
}

#[test]
fn test_collection_find() {
    let t = go_test!("TestCollection_Find");
    let _serial = serial();
    let coll = test_collection();
    fill_with_three(&coll);

    let project: Map<String, bool> = ["test", "test5", "test3"]
        .map(|field| (field.to_string(), true))
        .into_iter()
        .collect();
    let found = |find1| {
        let find4 = true;
        Slice::from(vec![Some(TestFind1 {
            find1,
            find4,
            ..TestFind1::default()
        })])
    };
    let cases: [(&str, Box<dyn GoValue + Sync>, i64, _); 4] = [
        (
            "find specific with map[string]interface{}",
            Box::new(number(2)),
            4,
            found(2),
        ),
        ("find all, but limit 1", Box::new(M::default()), 1, found(0)),
        (
            "use struct for query",
            Box::new(QueryFind1 { find1: 2 }),
            4,
            found(2),
        ),
        (
            "not found",
            Box::new(QueryFind1 { find1: 5 }),
            4,
            Slice::nil(),
        ),
    ];
    for (name, filter, n, expected) in cases {
        t.run_async(name, async {
            let ret: Slice<Option<TestFind1>> = coll
                .find(filter.as_ref(), n, Some(&project), None)
                .await
                .unwrap();
            assert_eq!(ret, expected);
        });
    }
}

#[test]
fn test_collection_remove() {
    let t = go_test!("TestCollection_Remove");
    let _serial = serial();
    let coll = test_collection();
    fill_with_three(&coll);

    let cases = [
        ("nil, should not remove", M::default(), None),
        ("empty, should not remove", bson_m! {}, None),
        ("remove matching 1", number(2), Some(2)),
        ("remove matching all", text("test2", "12"), Some(0)),
    ];
    for (name, filter, expected) in cases {
        t.run_async(name, async {
            let result = coll.remove(&filter).await;
            let Some(expected) = expected else {
                assert_eq!(result, Err(ERR_EMPTY_IN_REMOVE));
                return;
            };
            result.unwrap();
            let ret: Slice<Option<TestFind1>> = coll.find(&Empty {}, 4, None, None).await.unwrap();
            assert_eq!(ret.len(), expected);
        });
    }
}

#[test]
fn test_collection_find_one() {
    let t = go_test!("TestCollection_FindOne");
    let _serial = serial();
    let coll = test_collection();
    fill_with_three(&coll);

    // Go does not compare the documents, which the expected values of its test are meant for.
    let found = |find1| TestFind1 {
        find1,
        find2: "14".into(),
        find3: "".into(),
        find4: true,
    };
    let cases = [
        ("find test", number(1), Ok(found(1))),
        ("find multiple", text("test2", "12"), Ok(found(0))),
        ("find none", number(5), Err(ERR_NO_DOCUMENTS)),
    ];
    for (name, filter, expected) in cases {
        t.run_async(name, async {
            assert_eq!(coll.find_one(&filter, None).await, expected);
        });
    }
}

#[test]
fn test_collection_count() {
    let t = go_test!("TestCollection_Count");
    let _serial = serial();
    let coll = test_collection();
    fill_with_three(&coll);

    let cases = [
        (number(1), 4, 1),
        (text("test2", "12"), 0, 3),
        (text("test2", "12"), 1, 1),
        (text("test2", "123"), 4, 0),
    ];
    for (filter, n, expected) in cases {
        t.run_async("", async {
            assert_eq!(coll.count(&filter, n).await, Ok(expected));
        });
    }
}

#[test]
fn test_collection_bulk_create_only() {
    let t = go_test!("TestCollection_BulkCreateOnly");
    let _serial = serial();
    let coll = test_collection();
    let the_list = [
        UpdatePair::new(&text("test1", "2"), &test_update("2", true)),
        UpdatePair::new(&text("test1", "3"), &test_update("3", false)),
    ];

    for expected in [bulk_updated(0, 0, 2), bulk_updated(2, 0, 0)] {
        t.run_async("", async {
            let mut got = coll.bulk_create_only(&the_list).await.unwrap();
            assert_eq!(got.upserted_ids.len() as i64, expected.upserted_count);
            got.upserted_ids.clear();
            assert_eq!(got, expected);
        });
    }
}

/// The lists of the three cases that the Go tests of the bulk updates share. The collection has the
/// document "3" and not "2", and only the second list changes something in it.
fn prepare_bulk_update(
    coll: &Collection,
    wrap: impl Fn(TestUpdate) -> Box<dyn GoValue>,
) -> [Vec<UpdatePair>; 3] {
    let (filter1, filter2) = (text("test1", "2"), text("test1", "3"));
    block_on(coll.update(&filter2, &test_update("3", false))).unwrap();
    [false, true, true].map(|test3| {
        vec![
            UpdatePair::new(&filter1, wrap(test_update("2", true)).as_ref()),
            UpdatePair::new(&filter2, wrap(test_update("3", test3)).as_ref()),
        ]
    })
}

#[test]
fn test_collection_bulk_update_one_only() {
    let t = go_test!("TestCollection_BulkUpdateOneOnly");
    let _serial = serial();
    let coll = test_collection();
    let lists = prepare_bulk_update(&coll, |update| Box::new(update));

    for (the_list, modified) in lists.iter().zip([0, 1, 0]) {
        t.run_async("", async {
            let got = coll.bulk_update_one_only(the_list).await.unwrap();
            assert_eq!(got, bulk_updated(1, modified, 0));
        });
    }
}

#[test]
fn test_collection_bulk_update_one_only_no_set() {
    let t = go_test!("TestCollection_BulkUpdateOneOnlyNoSet");
    let _serial = serial();
    let coll = test_collection();
    let lists = prepare_bulk_update(&coll, |update| Box::new(bson_m! { "$set" => update }));

    for (the_list, modified) in lists.iter().zip([0, 1, 0]) {
        t.run_async("", async {
            let got = coll.bulk_update_one_only_no_set(the_list).await.unwrap();
            assert_eq!(got, bulk_updated(1, modified, 0));
        });
    }
}

#[test]
fn test_collection_bulk_update() {
    let t = go_test!("TestCollection_BulkUpdate");
    let _serial = serial();
    let coll = test_collection();
    let lists = prepare_bulk_update(&coll, |update| Box::new(update));
    let expected = [
        bulk_updated(1, 0, 1),
        bulk_updated(2, 1, 0),
        bulk_updated(2, 0, 0),
    ];

    for (the_list, expected) in lists.iter().zip(expected) {
        t.run_async("", async {
            let mut got = coll.bulk_update(the_list).await.unwrap();
            got.upserted_ids.clear();
            assert_eq!(got, expected);
        });
    }
}

#[test]
fn test_collection_create_index() {
    let t = go_test!("TestCollection_CreateIndex");
    let _serial = serial();
    let coll = test_collection();
    // Not the collection "test", which the other tests must find without this index.
    let coll = coll.client().collection("test_create_index");

    t.run_async("", async {
        let options = IndexOptions::builder()
            .expire_after(std::time::Duration::from_secs(30))
            .build();
        coll.create_index(doc! { "test1": 1 }, Some(options))
            .await
            .unwrap();
        let names = coll.documents().list_index_names().await.unwrap();
        assert_eq!(names.len(), 2);
    });
}

#[test]
fn test_collection_aggregate() {
    let t = go_test!("TestCollection_Aggregate");
    let _serial = serial();
    let coll = test_collection();
    let bid = |bid: &str| text("bid", bid);
    let rows = [
        ("test_aid0", "test_owner0", 4),
        ("test_aid0", "test_owner1", 5),
        ("test_aid0", "test_owner2", 3),
        ("test_aid1", "test_owner3", 4),
        ("test_aid1", "test_owner4", 2),
    ];
    for (aid, owner, test1) in rows {
        let filter = bid("test_bid0")
            .with("aid", &aid.to_string())
            .with("owner", &owner.to_string());
        let update = TestUpdateNumber {
            test1,
            test3: false,
        };
        block_on(coll.update(&filter, &update)).unwrap();
    }

    let sum = || text("$sum", "$test1");
    let group_all = || bson_m! { "_id" => Bson::Null, "sum" => sum() };
    let group1 = bson_m! {
        "_id" => bson_m! { "bid" => "$bid".to_string(), "aid" => "$aid".to_string() },
        "sum" => sum(),
    };
    let cases = [
        (
            bid("test_bid0").with("aid", &"test_aid0".to_string()),
            group_all(),
            Slice::from(vec![doc! { "_id": null, "sum": 12 }]),
        ),
        (
            bid("test_bid0"),
            group1,
            Slice::from(vec![
                doc! { "_id": { "bid": "test_bid0", "aid": "test_aid1" }, "sum": 6 },
                doc! { "_id": { "bid": "test_bid0", "aid": "test_aid0" }, "sum": 12 },
            ]),
        ),
        (bid("test_bid1"), group_all(), Slice::nil()),
    ];
    for (filter, group, expected) in cases {
        t.run_async("", async {
            let mut got = coll.aggregate(&filter, &group).await.unwrap();
            got.sort_by_key(|each| each.get_i32("sum").unwrap());
            assert_eq!(got, expected);
        });
    }
}

#[test]
fn test_collection_find_one_and_update_no_set() {
    let t = go_test!("TestCollection_FindOneAndUpdateNoSet");
    let _serial = serial();
    let coll = test_collection();
    let filter0 = bson_m! { "test" => 1isize, "test1" => "4".to_string() };
    block_on(coll.update(&filter0, &test_update("4", false))).unwrap();

    let update2 = || bson_m! { "$set" => test_update("3", false) };
    let new = || Some(test_update("3", false));
    let cases: [(Box<dyn GoValue + Sync>, bool, _); 5] = [
        (
            Box::new(bson_m! { "$set" => test_update("2", true) }),
            false,
            Some(test_update("4", false)),
        ),
        (Box::new(update2()), true, new()),
        (Box::new(test_update("5", true)), false, None),
        (Box::new(update2()), false, new()),
        (Box::new(update2()), true, new()),
    ];
    for (update, is_new, expected) in cases {
        t.run_async("", async {
            let got = coll
                .find_one_and_update_no_set(&number(1), update.as_ref(), is_new)
                .await;
            assert_eq!(got.ok().map(|got| got.decode().unwrap()), expected);
        });
    }
}

#[test]
fn test_collection_find_one_and_update() {
    let t = go_test!("TestCollection_FindOneAndUpdate");
    let _serial = serial();
    let coll = test_collection();
    let filter0 = bson_m! { "test" => 1isize, "test1" => "4".to_string() };
    block_on(coll.update(&filter0, &test_update("4", false))).unwrap();

    let cases = [
        (
            number(1),
            test_update("2", true),
            Some(test_update("4", false)),
        ),
        (
            number(1),
            test_update("3", false),
            Some(test_update("2", true)),
        ),
        (number(2), test_update("3", false), None),
    ];
    for (filter, update, expected) in cases {
        t.run_async("", async {
            let got = coll.find_one_and_update(&filter, &update, false).await;
            assert_eq!(got.ok().map(|got| got.decode().unwrap()), expected);
        });
    }
}
