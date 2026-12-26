use super::*;
use crate::go_test;

#[test]
fn test_match_comment_str() {
    let t = go_test!("TestMatchCommentStr");
    let forward = "※ \x1b[1;32mabcd\x1b[0;32m:轉錄至看板 SYSOP\x1b[m";
    let recommend = "\x1b[1;37m推 \x1b[33mabcd\x1b[m\x1b[33m: 讚\x1b[m";
    let tests = [
        ("forward at start", forward.to_string(), Some(0)),
        // The forward comment is not at the beginning of content, and it comes before the
        // recommend.
        (
            "forward after lines of content",
            format!("line1\nline2\n{forward}\n{recommend}"),
            Some("line1\nline2\n".len()),
        ),
        (
            "forward not at the beginning of a line",
            format!("x {forward}"),
            None,
        ),
        ("no comment", "abc\ndef".to_string(), None),
    ];
    for (name, content, want) in tests {
        t.run(name, || {
            assert_eq!(match_comment_str(content.as_bytes()), want)
        });
    }
}
