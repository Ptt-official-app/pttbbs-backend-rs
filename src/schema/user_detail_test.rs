use super::testcases_test::{test_user_detail0, test_user0};
use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::pttbbs::api::GUEST;
use crate::testutil::block_on;
use crate::types::NanoTS;

#[test]
fn test_update_user_detail() {
    let t = go_test!("TestUpdateUserDetail");
    let _state = setup_test();

    for update_nano_ts in [1234567890000000001, 1234567890000000002].map(NanoTS) {
        t.run_async("", async {
            let user = UserDetail {
                update_nano_ts,
                ..test_user_detail0()
            };
            assert_eq!(update_user_detail(&user).await, Ok(()));
        });
    }
}

#[test]
fn test_new_user_detail() {
    let t = go_test!("TestNewUserDetail");
    t.run("", || {
        let got = UserDetail::new(&test_user0(), NanoTS(123456790000000000));
        assert_eq!(got, test_user_detail0());
    });
}

#[test]
fn a_guest_has_the_configured_name() {
    let _serial = crate::testutil::serial();
    GUEST.set("visitor".to_string());
    let guest = UserDetail::new_guest(NanoTS(1));
    let perm_info = block_on(get_user_perm_info(&"visitor".into()));
    GUEST.reset();
    assert_eq!(guest.user_id, "visitor");
    assert_eq!(guest.justify, "visitor");
    // It is known without a database.
    let perm_info = perm_info.unwrap().unwrap();
    assert!(perm_info.over18);
    assert_eq!(perm_info.user_id, "visitor");
}
