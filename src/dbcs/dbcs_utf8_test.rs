use super::dbcs_utf8::{
    dbcs_to_utf8_per_line, dbcs_to_utf8_per_line_index_m, dbcs_to_utf8_per_line_next_utf8,
    dbcs_to_utf8_per_line_parse_color,
};
use super::testinit::setup_test;
use crate::go_test;
use crate::gocompat::{GoString, Slice};
use crate::testutil::fixture::dbcs_table;
use crate::types::{Color, Rune};

#[test]
fn test_dbcs_to_utf8_per_line_index_m() {
    let t = go_test!("Test_dbcsToUtf8PerLineIndexM");
    let _state = setup_test();
    for row in dbcs_table("Test_dbcsToUtf8PerLineIndexM") {
        t.run(&row.get::<String>("name"), || {
            let content_dbcs: GoString = row.get("args.contentDBCS");
            let idx: isize = row.get("args.idx");
            let idx_m = dbcs_to_utf8_per_line_index_m(content_dbcs.as_bytes(), idx as usize);
            let expected: isize = row.get("expectedIdxM");
            assert_eq!(idx_m.map_or(-1, |idx_m| idx_m as isize), expected);
        });
    }
}

#[test]
fn test_dbcs_to_utf8_per_line_next_utf8() {
    let t = go_test!("Test_dbcsToUtf8PerLineNextUtf8");
    let _state = setup_test();
    for row in dbcs_table("Test_dbcsToUtf8PerLineNextUtf8") {
        t.run(&row.get::<String>("name"), || {
            let content_dbcs: GoString = row.get("args.contentDBCS");
            let expected: GoString = row.get("expectedTheUtf8");
            let the_utf8 = dbcs_to_utf8_per_line_next_utf8(content_dbcs.as_bytes());
            assert_eq!(the_utf8, expected.as_bytes());
        });
    }
}

#[test]
fn test_dbcs_to_utf8_per_line_parse_color() {
    let t = go_test!("Test_dbcsToUtf8PerLineParseColor");
    let _state = setup_test();
    for row in dbcs_table("Test_dbcsToUtf8PerLineParseColor") {
        t.run(&row.get::<String>("name"), || {
            // The Rust function has no error to return.
            assert!(!row.get::<bool>("wantErr"));
            let color_dbcs: GoString = row.get("args.colorDBCS");
            let (color, is_color1) =
                dbcs_to_utf8_per_line_parse_color(color_dbcs.as_bytes(), row.get("args.origColor"));
            assert_eq!(is_color1, row.get::<bool>("expectedIsColor1"));
            assert_eq!(color, row.get::<Color>("expectedColor"));
        });
    }
}

#[test]
fn test_dbcs_to_utf8_per_line() {
    let t = go_test!("Test_dbcsToUtf8PerLine");
    let _state = setup_test();
    for row in dbcs_table("Test_dbcsToUtf8PerLine") {
        t.run(&row.get::<String>("name"), || {
            let content_dbcs: GoString = row.get("args.contentDBCS");
            let (line, new_color) =
                dbcs_to_utf8_per_line(content_dbcs.as_bytes(), row.get("args.color0"));
            assert_eq!(line, row.get::<Slice<Option<Rune>>>("expectedLine"));
            assert_eq!(new_color, row.get::<Color>("expectedNewColor"));
        });
    }
}
