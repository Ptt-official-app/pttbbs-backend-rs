use super::*;
use crate::go_test;
use crate::testutil::serial;

#[test]
fn test_to_url() {
    let t = go_test!("TestToURL");
    let _serial = serial();
    for (name, fboard_id, farticle_id, expected) in [
        (
            "should be {URL}/board/Baseball/article/M.1629685889.A.AEB",
            "Baseball",
            "M.1629685889.A.AEB",
            "http://localhost:5173/board/Baseball/article/M.1629685889.A.AEB",
        ),
        (
            "null board should return empty string",
            "",
            "M.1629685889.A.AEB",
            "",
        ),
        (
            "null article should return empty string",
            "Baseball",
            "",
            "",
        ),
    ] {
        t.run(name, || {
            assert_eq!(to_url(&fboard_id.into(), &farticle_id.into()), expected);
        });
    }
}
