use super::comment_test::setup_with_comments;
use super::*;
use crate::go_test;
use crate::pttbbs::ptttype::{COMMENT_TYPE_RECOMMEND, COMMENT_TYPE_REPLY};
use crate::types::NanoTS;

#[test]
fn test_get_all_comment_md5s() {
    let t = go_test!("TestGetAllCommentMD5s");
    let _state = setup_with_comments();

    let recommend = |comment_id: &str, nano_ts, md5: &str, the_date: &str| CommentMD5 {
        bboard_id: "test".into(),
        article_id: "test".into(),
        comment_id: comment_id.into(),
        the_type: COMMENT_TYPE_RECOMMEND,
        create_time: NanoTS(nano_ts),
        md5: md5.into(),
        sort_time: NanoTS(nano_ts),
        the_date: the_date.into(),
        ..Default::default()
    };
    let expected = vec![
        recommend(
            "EYFhmOhREkA:Es26f7U0EXdr7Gp4a9N8pQ",
            1261396680001000000,
            "Es26f7U0EXdr7Gp4a9N8pQ",
            "12/21 19:58",
        ),
        recommend(
            "EYFhmOhgVIA:gmrKWXE7BjV-1U89GcPqHg",
            1261396680002000000,
            "gmrKWXE7BjV-1U89GcPqHg",
            "12/21 19:58",
        ),
        recommend(
            "EYFhmOhvlsA:cpqbGyLoF_jIyITF4bv-rQ",
            1261396680003000000,
            "cpqbGyLoF_jIyITF4bv-rQ",
            "12/21 19:58",
        ),
        CommentMD5 {
            the_type: COMMENT_TYPE_REPLY,
            edit_nano_ts: NanoTS(1608551574000000000),
            ..recommend(
                "EYFhmOhvlsA:cpqbGyLoF_jIyITF4bv-rQ:R",
                1261396680003100000,
                "VMu8YlVFJ4k06pYnUILy4w",
                "",
            )
        },
        recommend(
            "EYFuT-Ew6AA:ALE6XIa5ARhXunryJTB3xg",
            1261410660000000000,
            "ALE6XIa5ARhXunryJTB3xg",
            "12/21 23:51",
        ),
    ];
    t.run_async("", async {
        let got = get_all_comment_md5s(&"test".into(), &"test".into()).await;
        assert_eq!(got, Ok(expected.into()));
    });
}
