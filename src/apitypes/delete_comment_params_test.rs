use super::*;
use crate::go_test;
use crate::gocompat::Bytes;
use crate::pttbbs::bbs::UUserID;
use crate::pttbbs::ptttype::{COMMENT_TYPE_DELETED, COMMENT_TYPE_RECOMMEND};
use crate::schema::Comment as CommentDB;
use crate::types::{DEFAULT_COLOR, NanoTS, Rune};

/// The first one of `testComments0`.
fn comment0() -> CommentDB {
    CommentDB {
        bboard_id: "test".into(),
        article_id: "test".into(),
        comment_id: "EYFhmOhREkA:Es26f7U0EXdr7Gp4a9N8pQ".into(),
        the_type: COMMENT_TYPE_RECOMMEND,
        owner: "foolfighter".into(),
        create_time: NanoTS(1261396680001000000),
        sort_time: NanoTS(1261396680001000000),
        content: vec![vec![Some(Rune {
            utf8: "土柯糞幾成有台北市戶籍啊？".into(),
            big5: b"\xa4g\xac_\xc1T\xb4X\xa6\xa8\xa6\xb3\xa5x\xa5_\xa5\xab\xa4\xe1\xc4y\xb0\xda\xa1H                        ".into(),
            color0: DEFAULT_COLOR,
            color1: DEFAULT_COLOR,
            dbcs: b"\xa4g\xac_\xc1T\xb4X\xa6\xa8\xa6\xb3\xa5x\xa5_\xa5\xab\xa4\xe1\xc4y\xb0\xda\xa1H                        ".into(),
            ..Default::default()
        })]
        .into()]
        .into(),
        md5: "Es26f7U0EXdr7Gp4a9N8pQ".into(),
        update_nano_ts: NanoTS(1334567890000000000),
        the_date: "12/21 19:58".into(),
        dbcs: b"\x1b[1;37m\xb1\xc0 \x1b[33mfoolfighter\x1b[m\x1b[33m: \xa4g\xac_\xc1T\xb4X\xa6\xa8\xa6\xb3\xa5x\xa5_\xa5\xab\xa4\xe1\xc4y\xb0\xda\xa1H                        \x1b[m 12/21 19:58\r".into(),
        ..Default::default()
    }
}

#[test]
fn test_delete_comment_params_to_comment() {
    let t = go_test!("TestDeleteCommentParams_ToComment");
    let _state = crate::types::testinit::set_is_test();
    let expected = CommentDB {
        bboard_id: "test".into(),
        article_id: "test".into(),
        comment_id: "EYFhmOhREkA:Es26f7U0EXdr7Gp4a9N8pQ".into(),
        the_type: COMMENT_TYPE_DELETED,
        delete_reason: "誤植".into(),
        owner: "foolfighter".into(),
        create_time: NanoTS(1261396680001000000),
        sort_time: NanoTS(1261396680001000000),
        content: vec![vec![Some(Rune {
            utf8: "teemocogs 刪除 foolfighter 的推文: 誤植".into(),
            color0: DEFAULT_COLOR,
            color1: DEFAULT_COLOR,
            dbcs: b"teemocogs \xa7R\xb0\xa3 foolfighter \xaa\xba\xb1\xc0\xa4\xe5: \xbb~\xb4\xd3".into(),
            ..Default::default()
        })]
        .into()]
        .into(),
        md5: "0xGS9JSnmb4xuerU1DQF1w".into(),
        update_nano_ts: NanoTS(1434567890000000000),
        dbcs: b"\x1b[1;30m(teemocogs \xa7R\xb0\xa3 foolfighter \xaa\xba\xb1\xc0\xa4\xe5: \xbb~\xb4\xd3)\x1b[m\r".into(),
        ..Default::default()
    };
    t.run("", || {
        let params = DeleteCommentParams {
            comment_id: comment0().comment_id,
            reason: "誤植".into(),
        };
        let got = params.to_comment(
            comment0(),
            &"teemocogs".into(),
            "127.0.0.1",
            NanoTS(1434567890000000000),
        );
        assert_eq!(got, expected);
    });
}

/// Each of the bytes has no Big5 code, see `docs/differences.md`.
#[test]
fn the_bytes_of_an_owner_that_is_not_utf8_are_kept() {
    let _state = crate::types::testinit::set_is_test();
    let comment = CommentDB {
        owner: b"\xa4\xa4"[..].into(),
        ..Default::default()
    };
    let user_id: UUserID = "a".into();
    let got = DeleteCommentParams::default().to_comment(comment, &user_id, "", NanoTS(1));
    assert_eq!(got.owner.as_bytes(), b"\xa4\xa4");
    let rune = got.content[0][0].as_ref().unwrap();
    let expected = ["a 刪除 ".as_bytes(), b"\xa4\xa4", " 的推文: ".as_bytes()];
    assert_eq!(rune.utf8.as_bytes(), expected.concat());
    let expected: Bytes = b"a \xa7R\xb0\xa3 \xff\xfd\xff\xfd \xaa\xba\xb1\xc0\xa4\xe5: ".into();
    assert_eq!(rune.dbcs, expected);
}
