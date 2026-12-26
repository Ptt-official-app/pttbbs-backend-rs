use super::testinit::{PackageTestState, setup_test};
use super::*;
use crate::go_test;
use crate::gocompat::Slice;
use crate::pttbbs::bbs::UUserID;
use crate::testutil::{block_on, fixture};
use crate::types::NanoTS;

fn setup() -> PackageTestState {
    let state = setup_test();
    block_on(async {
        for name in ["testComments0", "testComments1"] {
            let comments: Slice<Comment> = fixture::schema_var(name);
            update_comments(&comments, NanoTS(1234567890000000000))
                .await
                .unwrap();
        }
    });
    state
}

fn summaries0() -> Slice<CommentSummary> {
    fixture::schema_var("testCommentSummaries0")
}

async fn assert_summaries_of_go() {
    // excluding end_nano_ts
    let (start, end) = (NanoTS(1261396500000000000), NanoTS(1261396680003100001));
    let got = get_comment_summaries(&"test".into(), &"test".into(), start, end).await;
    let mut got = got.unwrap();
    got.sort_by_key(|each| each.create_time);
    assert_eq!(got, summaries0());
}

#[test]
fn test_get_comment_summaries() {
    let t = go_test!("TestGetCommentSummaries");
    let _state = setup();
    t.run_async("", assert_summaries_of_go());
}

#[test]
fn test_update_comment_summaries() {
    let t = go_test!("TestUpdateCommentSummaries");
    let _state = setup();
    t.run_async("", async {
        let (board, article) = ("test".into(), "test".into());
        let update_nano_ts = NanoTS(1334567890000000000);
        let result =
            update_comment_summaries(&board, &article, &summaries0(), update_nano_ts).await;
        assert_eq!(result, Ok(()));
        assert_summaries_of_go().await;
    });
}

#[test]
fn test_get_comment_summaries_by_owner_id() {
    let t = go_test!("TestGetCommentSummariesByOwnerID");
    let _state = setup();
    t.run_async("", async {
        let expected = summaries0()[3].clone();
        let owner = UUserID(expected.owner.to_text());
        let got = get_basic_comment_summaries_by_owner_id(&owner, NanoTS(0), false, 200).await;
        assert_eq!(got, Ok(vec![expected].into()));
    });
}
