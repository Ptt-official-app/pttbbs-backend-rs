use super::*;
use crate::dbcs::testinit::setup_test;
use crate::go_test;
use crate::gocompat::{Bytes, Slice};
use crate::pttbbs::bbs::UUserID;
use crate::schema::Comment;
use crate::testutil::fixture::{dbcs_table, dbcs_var};

#[test]
fn test_parse_comments() {
    let t = go_test!("TestParseComments");
    let _state = setup_test();

    // The article, the part of its comments, and the variable with all of the comments.
    let first = |n: usize| (n, "First", format!("testComment{n}"));
    let mut tests: Vec<_> = (0..=20).map(first).collect();
    tests.insert(12, (11, "TheRest", "testTheRestCommentsDBCS11".into()));
    tests.insert(16, (14, "TheRest", "testTheRestCommentsDBCS14".into()));
    tests.insert(21, (18, "TheRest", "testComment18".into()));

    let table = dbcs_table("TestParseComments");
    assert_eq!(table.len(), tests.len());
    for (row, (n, part, all_comments)) in table.iter().zip(tests) {
        let name: String = row.get("name");
        assert!(name.starts_with(&format!("{n}_")));
        assert_eq!(name.contains("rest"), part == "TheRest");
        let file = format!("test{n}");
        t.run(&name, || {
            let owner_id: UUserID = row.get("args.ownerID");
            let comments_dbcs: Bytes = dbcs_var(&file, &format!("test{part}CommentsDBCS{n}"));
            let all_comments_dbcs: Bytes = dbcs_var(&file, &all_comments);
            let expected: Slice<Comment> = dbcs_var(&file, &format!("test{part}Comments{n}"));
            let comments = parse_comments(&owner_id, &comments_dbcs, &all_comments_dbcs);
            assert_eq!(comments, expected);
        });
    }
}
