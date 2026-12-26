use super::rune::{big5_char_to_utf8, init_big5, utf8_char_to_big5};
use super::testinit::set_is_test;
use super::*;
use crate::go_test;
use crate::gocompat::GoString;

/// 這是ช ช้าง~聽起來很 cool～It says from google 翻譯 that it's an elephant.
const ELEPHANT_BIG5: &[u8] = &[
    0xb3, 0x6f, 0xac, 0x4f, 0xff, 0xfd, 0x20, 0xff, 0xfd, 0xff, 0xfd, 0xff, 0xfd, 0xff, 0xfd, 0x7e,
    0xc5, 0xa5, 0xb0, 0x5f, 0xa8, 0xd3, 0xab, 0xdc, 0x20, 0x63, 0x6f, 0x6f, 0x6c, 0xa1, 0xe3, 0x49,
    0x74, 0x20, 0x73, 0x61, 0x79, 0x73, 0x20, 0x66, 0x72, 0x6f, 0x6d, 0x20, 0x67, 0x6f, 0x6f, 0x67,
    0x6c, 0x65, 0x20, 0xc2, 0xbd, 0xc4, 0xb6, 0x20, 0x74, 0x68, 0x61, 0x74, 0x20, 0x69, 0x74, 0x27,
    0x73, 0x20, 0x61, 0x6e, 0x20, 0x65, 0x6c, 0x65, 0x70, 0x68, 0x61, 0x6e, 0x74, 0x2e,
];

const TONIGHT_UTF8: &str = "今晚我想來點﹖然後呢？～1﹢1=？test所以勒～";
const TONIGHT_BIG5: &[u8] = &[
    0xa4, 0xb5, 0xb1, 0xdf, 0xa7, 0xda, 0xb7, 0x51, 0xa8, 0xd3, 0xc2, 0x49, 0xa1, 0x53, 0xb5, 0x4d,
    0xab, 0xe1, 0xa9, 0x4f, 0xa1, 0x48, 0xa1, 0xe3, 0x31, 0xa1, 0xde, 0x31, 0x3d, 0xa1, 0x48, 0x74,
    0x65, 0x73, 0x74, 0xa9, 0xd2, 0xa5, 0x48, 0xb0, 0xc7, 0xa1, 0xe3,
];

#[test]
fn test_init_big5() {
    let t = go_test!("Test_initBig5");
    let _state = set_is_test();

    let tests = [
        ([0x89, 0x71], '辑', [0x89, 0x71]),
        ([0xa4, 0xad], '五', [0xa4, 0xad]),
        ([0xa3, 0xb8], 'ㄧ', [0xa3, 0xb8]),
        ([0xa4, 0x40], '一', [0xa4, 0x40]),
        ([0xb3, 0xfc], '壹', [0xb3, 0xfc]),
        ([0x85, 0x55], '词', [0x85, 0x55]),
        ([0x82, 0xab], '直', [0xaa, 0xbd]),
        ([0x9d, 0xde], '♥', [0x9d, 0xde]),
        ([0x99, 0xfc], '㈲', [0x99, 0xfc]),
        ([0x9d, 0x7b], '弻', [0x9d, 0x7b]),
    ];
    for (big5, utf8, big5_from_utf8) in tests {
        t.run("", || {
            init_big5().unwrap();
            assert_eq!(big5_char_to_utf8(big5), Some(utf8));
            assert_eq!(utf8_char_to_big5(utf8), Some(big5_from_utf8));
        });
    }
}

#[test]
fn test_rune_utf8_to_big5() {
    let t = go_test!("TestRune_Utf8ToBig5");
    let _state = set_is_test();

    let tests: [(&str, &[u8]); 3] = [
        (TONIGHT_UTF8, TONIGHT_BIG5),
        (
            "這是ช ช้าง~聽起來很 cool～It says from google 翻譯 that it's an elephant.",
            ELEPHANT_BIG5,
        ),
        ("䶜", &[0xff, 0xfd]),
    ];
    for (utf8, expected) in tests {
        t.run("", || {
            let mut r = Rune {
                utf8: utf8.into(),
                ..Rune::default()
            };
            r.utf8_to_big5();
            assert_eq!(&r.big5[..], expected);
        });
    }
}

#[test]
fn test_rune_big5_to_utf8() {
    let t = go_test!("TestRune_Big5ToUtf8");
    let _state = set_is_test();

    let tests = [
        (TONIGHT_BIG5, TONIGHT_UTF8),
        (
            ELEPHANT_BIG5,
            "這是 ~聽起來很 cool～It says from google 翻譯 that it's an elephant.",
        ),
    ];
    for (big5, expected) in tests {
        t.run("", || {
            let mut r = Rune {
                big5: big5.into(),
                ..Rune::default()
            };
            r.big5_to_utf8();
            assert_eq!(r.utf8, GoString::from(expected));
        });
    }
}

#[test]
fn test_strings_split_as_rune() {
    let t = go_test!("TestStringsSplitAsRune");

    let tests: [(&str, &[&str]); 5] = [
        ("再來 然後", &["再來", "然後"]),
        ("再來", &["再來"]),
        ("再來 然後 ", &["再來", "然後", ""]),
        (" 再來 然後", &["", "再來", "然後"]),
        (" 再來 然後 ", &["", "再來", "然後", ""]),
    ];
    for (text, expected) in tests {
        t.run("", || {
            assert_eq!(strings_split_as_rune(text, ' '), expected);
        });
    }
}

#[test]
fn four_byte_characters_and_invalid_utf8_become_unknown() {
    let _state = set_is_test();

    let tests: [(&[u8], &[u8]); 7] = [
        ("a😀b".as_bytes(), b"a\xff\xfdb"),
        ("😀😀".as_bytes(), b"\xff\xfd\xff\xfd"),
        (b"a\xffb", b"a\xff\xfdb"),
        (b"\x80\x80", b"\xff\xfd\xff\xfd"),
        // Characters that are cut at the end.
        (b"a\xe4\xb8", b"a\xff\xfd"),
        (b"a\xc3", b"a\xff\xfd"),
        (b"a\xf0\x9f\x98", b"a\xff\xfd"),
    ];
    for (utf8, expected) in tests {
        assert_eq!(&utf8_to_big5(utf8)[..], expected, "{utf8:?}");
    }
}

/// The cost must grow with the length only.
#[test]
fn a_long_text_is_converted_in_linear_time() {
    const COUNT: usize = 300_000;
    let _state = set_is_test();
    let text = "😀".repeat(COUNT);

    let start = std::time::Instant::now();
    let big5 = utf8_to_big5(&text);
    let elapsed = start.elapsed();

    assert_eq!(big5.len(), 2 * COUNT);
    // Linear time takes well under a second, quadratic time most of a minute.
    assert!(elapsed.as_secs() < 10, "took {elapsed:?}");
}
