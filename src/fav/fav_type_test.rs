use super::testcases_test::{board, folder, line};
use super::*;
use crate::go_test;

#[test]
fn test_fav_type_get_id() {
    let t = go_test!("TestFavType_GetID");
    let tests = [
        (board(0, 2), 2),
        (line(0, 3), 3),
        (folder(0, 4, "", Fav::default()), 4),
    ];
    for (ft, expected) in tests {
        t.run("", || assert_eq!(ft.get_id(), expected));
    }
}
