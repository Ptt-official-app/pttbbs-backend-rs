use super::*;
use crate::go_test;
use crate::gocompat::{Bytes, Slice};
use crate::pttbbs::ptttype::COMMENT_TYPE_REPLY;
use crate::schema::Comment as CommentDB;
use crate::types::{DEFAULT_COLOR, NanoTS, Rune};

/// One rune in each line.
fn content(lines: &[(&str, Bytes)]) -> Slice<Slice<Option<Rune>>> {
    let line = |(utf8, dbcs): &(&str, Bytes)| {
        let rune = Rune {
            utf8: (*utf8).into(),
            color0: DEFAULT_COLOR,
            color1: DEFAULT_COLOR,
            dbcs: dbcs.clone(),
            ..Default::default()
        };
        Slice::from(vec![Some(rune)])
    };
    lines.iter().map(line).collect()
}

#[test]
fn test_reply_comment_params_to_comment() {
    let t = go_test!("TestReplyCommentParams_ToComment");
    let _state = crate::types::testinit::set_is_test();
    let params = ReplyCommentParams {
        comment_id: "testCommmentID0".into(),
        content: content(&[
            ("", Bytes::nil()),
            ("test123123", Bytes::nil()),
            ("", Bytes::nil()),
            ("test124124", Bytes::nil()),
            ("", Bytes::nil()),
            ("test125125", Bytes::nil()),
        ]),
    };
    let expected = CommentDB {
        bboard_id: "test".into(),
        article_id: "test".into(),
        comment_id: "testCommmentID0:R".into(),
        the_type: COMMENT_TYPE_REPLY,
        ref_ids: vec!["testCommmentID0".into()].into(),
        owner: "SYSOP".into(),
        content: content(&[
            ("", "\r".into()),
            ("test123123", "test123123\r".into()),
            ("", "\r".into()),
            ("test124124", "test124124\r".into()),
            ("", "\r".into()),
            ("test125125", "test125125\r".into()),
        ]),
        dbcs: "\r\ntest123123\r\n\r\ntest124124\r\n\r\ntest125125\r".into(),
        create_time: NanoTS(1334567890000000000),
        md5: "UWpO9RU5jvf1CQqXwdNLzg".into(),
        new_create_time: NanoTS(1334567890000000000),
        sort_time: NanoTS(1234567890000100000),
        edit_nano_ts: NanoTS(1334567890000000000),
        update_nano_ts: NanoTS(1334567890000000000),
        ..Default::default()
    };
    t.run("", || {
        let got = params.to_comment(
            &"SYSOP".into(),
            "",
            &"test".into(),
            &"test".into(),
            NanoTS(1234567890000000000),
            NanoTS(1334567890000000000),
        );
        assert_eq!(got, expected);
    });
}
