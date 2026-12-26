use super::*;
use crate::dbcs::testinit::setup_test;
use crate::go_test;

/// Truncated and malformed comment lines must not panic.
#[test]
fn test_parse_comments_malformed() {
    let t = go_test!("TestParseComments_malformed");
    let _state = setup_test();

    const EDIT: &[u8] = b"\xa1\xb0 \xbds\xbf\xe8: ";
    const FORWARD: &[u8] = b"\xa1\xb0 \x1b[1;32mabcd\x1b[0;32m:\xc2\xe0\xbf\xfd\xa6\xdc";
    const RECOMMEND: &[u8] = b"\x1b[1;37m\xb1\xc0 \x1b[33mabcd\x1b[m\x1b[33m: 77";

    let tests: [(&str, &[&[u8]]); 11] = [
        ("edit: empty", &[EDIT]),
        ("edit: owner only", &[EDIT, b"abcd "]),
        ("edit: no closing paren", &[EDIT, b"abcd (1.2.3.4"]),
        ("edit: no date", &[EDIT, b"abcd (1.2.3.4)"]),
        (
            "edit: old format no closing paren",
            &[EDIT, b"abcd \xa8\xd3\xa6\xdb: 1.2.3.4 (03/18"],
        ),
        (
            "reply then edit: empty user",
            &[b"reply\n", EDIT, b"(1.2.3.4), 03/21/2021 03:04:47\n"],
        ),
        (
            "reply then edit: truncated date",
            &[b"reply\n", EDIT, b"abcd (1.2.3.4), 03/21/2021"],
        ),
        (
            "forward: ends after board prefix",
            &[FORWARD, b"\xac\xdd\xaaO "],
        ),
        ("forward: ends after marker", &[FORWARD]),
        (
            "comment: ESC right after infix",
            &[&RECOMMEND[..RECOMMEND.len() - 3], b"\x1b"],
        ),
        (
            "comment: ESC directly after infix",
            &[b"\x1b[1;37m\xb1\xc0 \x1b[33m\x1b[m\x1b[33m\x1b"],
        ),
    ];
    for (name, parts) in tests {
        t.run(name, || {
            let text = parts.concat();
            parse_comments(&"SYSOP".into(), &text, &text);
            let text = [RECOMMEND, b"\n", &text].concat();
            parse_comments(&"SYSOP".into(), &text, &text);
        });
    }
}
