use super::comment_test::{comments0, setup_with_comments};
use super::*;
use crate::go_test;
use crate::types::NanoTS;

#[test]
fn test_get_all_comment_dbcss() {
    let t = go_test!("TestGetAllCommentDBCSs");
    let _state = setup_with_comments();
    t.run_async("", async {
        let times = [
            ("EYFhmOhREkA:Es26f7U0EXdr7Gp4a9N8pQ", 1261396680001000000),
            ("EYFhmOhgVIA:gmrKWXE7BjV-1U89GcPqHg", 1261396680002000000),
            ("EYFhmOhvlsA:cpqbGyLoF_jIyITF4bv-rQ", 1261396680003000000),
            ("EYFhmOhvlsA:cpqbGyLoF_jIyITF4bv-rQ:R", 1261396680003100000),
            ("EYFuT-Ew6AA:ALE6XIa5ARhXunryJTB3xg", 1261410660000000000),
        ];
        let comments = comments0();
        assert_eq!(comments.len(), times.len());
        let expected: Vec<CommentDBCS> = times
            .into_iter()
            .zip(comments)
            .map(|((comment_id, sort_time), comment)| CommentDBCS {
                bboard_id: "test".into(),
                article_id: "test".into(),
                comment_id: comment_id.into(),
                sort_time: NanoTS(sort_time),
                dbcs: comment.dbcs,
            })
            .collect();
        assert_eq!(
            expected[3].dbcs[..],
            b"\r\ntest123123\r\n\r\ntest124124\r\n\r\ntest125125\r\n\r"[..]
        );
        let got = get_all_comment_dbcss(&"test".into(), &"test".into()).await;
        assert_eq!(got, Ok(expected.into()));
    });
}
