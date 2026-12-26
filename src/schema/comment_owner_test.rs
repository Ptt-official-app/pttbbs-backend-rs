//! The owner of a comment is cut out of its bytes, so it can be text that is not valid UTF-8. The
//! expected values come from `tools/schema/comment_owner_test.go`.

use mongodb::bson::{RawDocumentBuf, doc};

use super::testinit::setup_test;
use super::*;
use crate::gocompat::bson::elements;
use crate::gocompat::{GoString, json};
use crate::testutil::{block_on, fixture, mongo_database};
use crate::types::NanoTS;

const NOW: NanoTS = NanoTS(1234567890123456789);
const FIXTURE: &str = "schema/comment_owner.bson";

fn comment() -> Comment {
    Comment {
        bboard_id: "1_board".into(),
        article_id: "owner".into(),
        comment_id: "owner".into(),
        owner: b"a\xa4\xa4 \xff\xe4\xb8\xad\xe4\xb8"[..].into(),
        create_time: NOW,
        sort_time: NOW,
        update_nano_ts: NOW,
        ..Default::default()
    }
}

/// The name, the type and the bytes of each field.
fn fields(document: &[u8]) -> Vec<(GoString, u8, &[u8])> {
    let fields = elements(document).unwrap().map(Result::unwrap);
    fields
        .map(|(key, value)| (key.as_bytes().into(), value.element_type, value.data))
        .collect()
}

pub(super) async fn write_owner() {
    assert_eq!(update_comments(&[comment()], NOW).await, Ok(()));
}

pub(super) async fn read_owner() {
    let (board, article) = (&"1_board".into(), &"owner".into());
    let got = get_comments(board, article, NanoTS(0), &"".into(), false, 10).await;
    assert_eq!(got, Ok(vec![comment()].into()));
    let got = get_comment_summaries(board, article, NOW, NanoTS(NOW.0 + 1)).await;
    let owners: Vec<GoString> = got.unwrap().into_iter().map(|each| each.owner).collect();
    assert_eq!(owners, [comment().owner]);
}

#[test]
fn the_bytes_of_the_owner_are_stored_like_in_go() {
    let _state = setup_test();
    block_on(async {
        write_owner().await;
        let comments = mongo_database().await;
        let comments = comments.collection::<RawDocumentBuf>("comment");
        let stored = comments.find_one(doc! { "cid": "owner" });
        let stored = stored.projection(doc! { "_id": 0 }).await.unwrap().unwrap();
        let mut stored = fields(stored.as_bytes());
        // The first fields come from the filter, whose order is random in Go.
        stored.sort();
        let expected = std::fs::read(format!("tests/fixtures/{FIXTURE}")).unwrap();
        let (_, expected) = elements(&expected).unwrap().next().unwrap().unwrap();
        assert_eq!(stored, fields(expected.data));
        read_owner().await;
    });
}

#[test]
fn invalid_bytes_of_the_owner_are_replaced_in_json() {
    let expected: String = fixture::bson_var(FIXTURE, "json");
    let got = String::from_utf8(json::to_vec(&comment()).unwrap()).unwrap();
    assert_eq!(got, expected);
    let owner = "\"Owner\":\"a\\ufffd\\ufffd \\ufffd中\\ufffd\\ufffd\"";
    assert!(got.contains(owner), "{got}");
}
