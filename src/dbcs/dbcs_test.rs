use super::dbcs::{
    Lines, big5_to_utf8, dbcs_parse_color, dbcs_to_big5, utf8_to_dbcs, utf8_to_dbcs_by_line,
    utf8_to_dbcs_by_rune,
};
use super::state::DBCSState;
use super::testinit::setup_test;
use crate::go_test;
use crate::gocompat::{Bytes, Slice};
use crate::testutil::fixture::{dbcs_table, dbcs_var};
use crate::types::{Color, Rune};

fn case_name(n: usize) -> String {
    let filename: String = dbcs_var(&format!("test{n}"), &format!("testFilename{n}"));
    format!("{n}_{filename}_content")
}

#[test]
fn test_dbcs_to_big5() {
    let t = go_test!("Test_dbcsToBig5");
    let _state = setup_test();
    for n in 0..=16 {
        t.run(&case_name(n), || {
            let file = format!("test{n}");
            let content: Bytes = dbcs_var(&file, &format!("testContent{n}"));
            let expected: Lines = dbcs_var(&file, &format!("testContent{n}Big5"));
            assert_eq!(dbcs_to_big5(&content), expected);
        });
    }
}

#[test]
fn test_big5_to_utf8() {
    let t = go_test!("Test_big5ToUtf8");
    let _state = setup_test();
    for n in 0..=11 {
        t.run(&case_name(n), || {
            let file = format!("test{n}");
            let lines: Lines = dbcs_var(&file, &format!("testContent{n}Big5"));
            let expected: Lines = dbcs_var(&file, &format!("testContent{n}Utf8"));
            assert_eq!(big5_to_utf8(lines), expected);
        });
    }
}

#[test]
fn test_utf8_to_big5_by_rune() {
    let t = go_test!("Test_utf8ToBig5ByRune");
    let _state = setup_test();
    for row in dbcs_table("Test_utf8ToBig5ByRune") {
        t.run(&row.get::<String>("name"), || {
            let mut the_rune: Rune = row.get("args.theRune");
            let (big5, new_color) = utf8_to_dbcs_by_rune(
                &mut the_rune,
                row.get("args.color"),
                row.get("args.isAddCR"),
            );
            assert_eq!(*big5, row.get::<Bytes>("expectedTheBig5"));
            assert_eq!(new_color, row.get::<Color>("expectedNewColor"));
        });
    }
}

#[test]
fn test_utf8_to_big5_by_line() {
    let t = go_test!("Test_utf8ToBig5ByLine");
    let _state = setup_test();
    for row in dbcs_table("Test_utf8ToBig5ByLine") {
        t.run(&row.get::<String>("name"), || {
            let mut line: Slice<Option<Rune>> = row.get("args.line");
            let (big5, new_color) = utf8_to_dbcs_by_line(&mut line, row.get("args.color"));
            assert_eq!(big5, row.get::<Bytes>("expectedLineBig5"));
            assert_eq!(new_color, row.get::<Color>("expectedNewColor"));
        });
    }
}

#[test]
fn test_utf8_to_dbcs() {
    let t = go_test!("TestUtf8ToDBCS");
    let _state = setup_test();
    for row in dbcs_table("TestUtf8ToDBCS") {
        t.run(&row.get::<String>("name"), || {
            let mut utf8: Lines = row.get("args.utf8");
            let expected: Slice<Bytes> = row.get("expectedBig5");
            assert_eq!(utf8_to_dbcs(&mut utf8), expected);
        });
    }
}

#[test]
fn test_dbcs_parse_color() {
    let t = go_test!("Test_dbcsParseColor");
    for row in dbcs_table("Test_dbcsParseColor") {
        t.run(&row.get::<String>("name"), || {
            let (color, n_bytes) = dbcs_parse_color(&row.get::<Bytes>("dbcs"));
            assert_eq!(color, row.get::<Color>("want"));
            assert_eq!(n_bytes as isize, row.get::<isize>("want2"));
        });
    }
}

#[test]
#[should_panic(expected = "a nil rune")]
fn a_nil_rune_is_not_converted() {
    utf8_to_dbcs(&mut [vec![None].into()]);
}

#[test]
fn a_state_is_printed_with_its_name() {
    let names = [0, 1, 2, 3, 4].map(|state| DBCSState(state).string());
    assert_eq!(names, ["none", "lead", "tail", "color", "unknown"]);
}
