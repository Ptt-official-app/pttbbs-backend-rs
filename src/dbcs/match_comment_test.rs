use std::sync::mpsc;
use std::time::Duration;

use super::*;
use crate::dbcs::testinit::setup_test;
use crate::go_test;

/// The name, the parts of the content, and the offset of the first comment.
type MatchCase = (&'static str, &'static [&'static [u8]], Option<usize>);

const FORWARD_INFIX: &[u8] = b"\x1b[0;32m:\xc2\xe0\xbf\xfd\xa6\xdc";

#[test]
fn test_match_comment_forward() {
    let t = go_test!("TestMatchComment_forward");
    let tests: [MatchCase; 7] = [
        (
            "forward at start",
            &[
                b"\xa1\xb0 \x1b[1;32mabcd",
                FORWARD_INFIX,
                b"\xac\xdd\xaaO Mavericks",
            ],
            Some(0),
        ),
        (
            "forward after newline",
            &[b"x\n\xa1\xb0 \x1b[1;32mabcd", FORWARD_INFIX],
            Some(2),
        ),
        // The first marker is not a forward comment, the second one is: the offset must be
        // relative to the whole content.
        (
            "offset after skipped marker",
            &[
                b"abc def",
                FORWARD_INFIX,
                b"\n\xa1\xb0 \x1b[1;32mabcd",
                FORWARD_INFIX,
            ],
            Some(7 + FORWARD_INFIX.len() + 1),
        ),
        // The second "※ " is not at the beginning of a line.
        (
            "skipped marker only",
            &[b"abc def", FORWARD_INFIX, b"\xa1\xb0 x", FORWARD_INFIX],
            None,
        ),
        (
            "marker too close to the beginning",
            &[b"ab", FORWARD_INFIX],
            None,
        ),
        (
            "marker without leading space",
            &[b"abc", FORWARD_INFIX],
            None,
        ),
        ("no marker", &[b"abc"], None),
    ];
    for (name, content, want) in tests {
        t.run(name, || assert_eq!(match_comment(&content.concat()), want));
    }
}

#[test]
fn test_match_comment_deleted() {
    let t = go_test!("TestMatchComment_deleted");
    const DELETED: &[u8] = b"\x1b[1;30m(abc \xa7R\xb0\xa3 abc \xaa\xba\xb1\xc0\xa4\xe5: x)\x1b[m";
    let tests: [MatchCase; 6] = [
        ("deleted at start", &[DELETED], Some(0)),
        ("deleted after newline", &[b"x\n", DELETED], Some(2)),
        // The first prefix is not a deleted comment: the offset must be relative to the whole
        // content.
        (
            "offset after skipped prefix",
            &[b"\x1b[1;30m(abc def\n", DELETED],
            Some(b"\x1b[1;30m(abc def\n".len()),
        ),
        (
            "deleted not at the beginning of a line",
            &[b"x ", DELETED],
            None,
        ),
        // A mid-line occurrence must not hide the comment on the next line.
        (
            "deleted after a mid-line occurrence",
            &[b"x ", DELETED, b"\n", DELETED],
            Some(b"x ".len() + DELETED.len() + b"\n".len()),
        ),
        ("no deleted", &[b"abc"], None),
    ];
    for (name, content, want) in tests {
        t.run(name, || assert_eq!(match_comment(&content.concat()), want));
    }
}

/// The forward marker appears twice in the same comment region.
#[test]
fn test_parse_comments_no_progress() {
    let _t = go_test!("TestParseComments_noProgress");
    let _state = setup_test();
    let comments_dbcs = [b"x\nabc def", FORWARD_INFIX, b"\xa1\xb0 x", FORWARD_INFIX].concat();
    let n_bytes = comments_dbcs.len();

    let (done, is_done) = mpsc::channel();
    std::thread::spawn(move || {
        let comments = parse_comments(&"SYSOP".into(), &comments_dbcs, &comments_dbcs);
        done.send(comments.len()).unwrap();
    });
    let n_comments = is_done.recv_timeout(Duration::from_secs(5));
    assert!(n_comments.expect("parse_comments terminates") <= n_bytes);
}

#[test]
fn test_match_comment_short_content() {
    let _t = go_test!("TestMatchComment_shortContent");
    match_comment(&[b"abc", FORWARD_INFIX].concat());
}
