use super::testinit::{PackageTestState, setup_test};
use super::*;
use crate::go_test;
use crate::gocompat::Slice;
use crate::pttbbs::ptttype::{COMMENT_TYPE_BOO, COMMENT_TYPE_REPLY};
use crate::testutil::{block_on, fixture};
use crate::types::{CommentID, NanoTS, Rune};

/// `testComments0`: four comments and a reply of the article `test` on the board `test`.
pub(super) fn comments0() -> Slice<Comment> {
    fixture::schema_var("testComments0")
}

/// Stores [`comments0`].
pub(super) fn setup_with_comments() -> PackageTestState {
    let state = setup_test();
    block_on(update_comments(&comments0(), NanoTS(1334567890000000000))).unwrap();
    state
}

#[test]
fn test_update_comments() {
    let t = go_test!("TestUpdateComments");
    let _state = setup_test();
    for _ in 0..2 {
        t.run_async("", async {
            let result = update_comments(&comments0(), NanoTS(1234567890000000000)).await;
            assert_eq!(result, Ok(()));
            let count = count_comments(&"test".into(), &"test".into()).await;
            assert_eq!(count, Ok(5));
        });
    }
}

#[test]
fn test_comment_clean_reply() {
    let t = go_test!("TestComment_CleanReply");
    for (reply, expected) in [
        ("testReply0", "testExpectedReply0"),
        ("testReply1", "testExpectedReply1"),
    ] {
        t.run("", || {
            let mut reply: Comment = fixture::schema_var(reply);
            reply.clean_reply();
            assert_eq!(reply, fixture::schema_var(expected));
        });
    }
}

#[test]
fn test_count_comments() {
    let t = go_test!("TestCountComments");
    let _state = setup_with_comments();
    t.run_async("", async {
        let count = count_comments(&"test".into(), &"test".into()).await;
        assert_eq!(count, Ok(5));
    });
}

#[test]
fn test_get_comments() {
    let t = go_test!("TestGetComments");
    let _state = setup_with_comments();
    let comments = comments0();
    let cases = [
        (0, "", true, [4, 3]),
        (
            1261396680003100000,
            "EYFhmOhvlsA:cpqbGyLoF_jIyITF4bv-rQ:R",
            true,
            [3, 2],
        ),
        (0, "", false, [0, 1]),
        (
            1261396680002000000,
            "EYFhmOhgVIA:gmrKWXE7BjV-1U89GcPqHg",
            false,
            [1, 2],
        ),
    ];
    for (create_nano_ts, comment_id, descending, expected) in cases {
        t.run_async("", async {
            let (board, article, comment) = ("test".into(), "test".into(), comment_id.into());
            let from = NanoTS(create_nano_ts);
            let got = get_comments(&board, &article, from, &comment, descending, 2).await;
            let expected = expected.map(|idx: usize| comments[idx].clone());
            assert_eq!(got.unwrap().into_vec(), expected);
        });
    }
}

#[test]
fn test_comment_set_sort_time() {
    let t = go_test!("TestComment_SetSortTime");
    let cases = [
        ("test0", COMMENT_TYPE_BOO, "ESIQ9HaNtAA:md50"),
        ("test1:R", COMMENT_TYPE_REPLY, "test1:R"),
    ];
    for (comment_id, the_type, expected) in cases {
        t.run("", || {
            let mut comment = Comment {
                comment_id: comment_id.into(),
                the_type,
                md5: "md50".into(),
                ..Default::default()
            };
            comment.set_sort_time(NanoTS(1234567890000000000));
            let expected = Comment {
                comment_id: expected.into(),
                the_type,
                md5: "md50".into(),
                sort_time: NanoTS(1234567890000000000),
                ..Default::default()
            };
            assert_eq!(comment, expected);
        });
    }
}

#[test]
fn test_get_comment_map_by_comment_ids() {
    let t = go_test!("TestGetCommentMapByCommentIDs");
    let _state = setup_with_comments();
    t.run_async("", async {
        let comments = comments0();
        let ids = [
            "EYFhmOhREkA:Es26f7U0EXdr7Gp4a9N8pQ",
            "EYFhmOhgVIA:gmrKWXE7BjV-1U89GcPqHg",
        ]
        .map(CommentID::from);
        let got = get_comment_map_by_comment_ids(
            &"test".into(),
            &"test".into(),
            &ids.clone().into_iter().collect(),
        )
        .await
        .unwrap();
        assert_eq!(got.len(), 2);
        for (id, expected) in ids.iter().zip(comments.iter()) {
            assert_eq!(got.get(id), Some(expected));
        }
    });
}

#[test]
#[should_panic(expected = "nil rune")]
fn a_nil_rune_cannot_be_cleaned() {
    let line: Slice<Option<Rune>> = vec![None].into();
    let mut comment = Comment {
        content: vec![line].into(),
        ..Default::default()
    };
    comment.clean_reply();
}
