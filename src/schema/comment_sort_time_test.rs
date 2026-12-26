use super::comment_test::setup_with_comments;
use super::*;
use crate::go_test;
use crate::gocompat::Map;
use crate::types::{CommentID, NanoTS};

#[test]
fn test_get_comment_sort_time_map_by_comment_ids() {
    let t = go_test!("TestGetCommentSortTimeMapByCommentIDs");
    let _state = setup_with_comments();
    t.run_async("", async {
        let expected: Map<CommentID, NanoTS> = [
            ("EYFhmOhREkA:Es26f7U0EXdr7Gp4a9N8pQ", 1261396680001000000),
            ("EYFhmOhgVIA:gmrKWXE7BjV-1U89GcPqHg", 1261396680002000000),
        ]
        .into_iter()
        .map(|(comment_id, sort_time)| (comment_id.into(), NanoTS(sort_time)))
        .collect();
        let ids = expected.iter().map(|(comment_id, _)| comment_id.clone());
        let ids = ids.collect();
        let (board, article) = ("test".into(), "test".into());
        let got = get_comment_sort_time_map_by_comment_ids(&board, &article, &ids).await;
        assert_eq!(got, Ok(expected));
    });
}
