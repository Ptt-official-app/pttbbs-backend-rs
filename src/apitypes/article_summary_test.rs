use super::*;
use crate::go_test;
use crate::types::{DEBUG, DEV, INFO, PRODUCTION, SERVICE_MODE};

#[test]
fn test_to_ftitle() {
    let t = go_test!("TestToFTitle");
    let _state = crate::types::testinit::set_is_test();
    for (service_mode, expected) in [
        (DEV, "[測試]某個標題"),
        (PRODUCTION, "某個標題"),
        (INFO, "某個標題"),
        (DEBUG, "某個標題"),
    ] {
        t.run("", || {
            SERVICE_MODE.set(service_mode.into());
            assert_eq!(to_ftitle("某個標題"), expected);
        });
    }
}
