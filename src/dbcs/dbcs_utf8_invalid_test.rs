use super::dbcs_utf8::{dbcs_to_utf8_per_line, dbcs_to_utf8_per_line_next_utf8};
use super::testinit::setup_test;
use crate::go_test;
use crate::types::DEFAULT_COLOR;

/// The name, the text, and the `dbcs_str` of each rune.
type InvalidCase = (&'static str, &'static [u8], &'static [&'static [u8]]);

/// An invalid UTF-8 byte right after a color code is one byte of the text.
#[test]
fn test_dbcs_to_utf8_per_line_invalid_utf8() {
    let t = go_test!("Test_dbcsToUtf8PerLine_invalidUtf8");
    let _state = setup_test();
    let tests: [InvalidCase; 3] = [
        (
            "color1 then invalid byte at end",
            b"\x1b[131m\xb1",
            &[b"\x1b[131m\xb1"],
        ),
        (
            "color1 then invalid byte then text",
            b"\x1b[131m\xb1abc",
            &[b"\x1b[131m\xb1", b"abc"],
        ),
        (
            "color0 + color1 then invalid byte at end",
            b"\x1b[33m\x1b[131m\xb1",
            &[b"\x1b[33m\x1b[131m\xb1"],
        ),
    ];
    for (name, text, want_dbcs) in tests {
        t.run(name, || {
            let (line, _) = dbcs_to_utf8_per_line(text, DEFAULT_COLOR);
            let got: Vec<&[u8]> = line
                .iter()
                .map(|each| each.as_ref().unwrap().dbcs_str.as_bytes())
                .collect();
            assert_eq!(got, want_dbcs);
        });
    }
}

#[test]
fn test_dbcs_to_utf8_per_line_next_utf8_invalid_utf8() {
    let _t = go_test!("Test_dbcsToUtf8PerLineNextUtf8_invalidUtf8");
    assert_eq!(dbcs_to_utf8_per_line_next_utf8(b"\xb1"), b"\xb1");
    assert_eq!(dbcs_to_utf8_per_line_next_utf8(b"\xb1abc"), b"\xb1");
}
