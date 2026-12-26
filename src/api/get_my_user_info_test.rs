use super::testinit::{
    TEST_IP, TestRequest, deserialize_user_detail_and_update_db_for_test, setup_test,
};
use super::*;
use crate::go_test;
use crate::pttbbs::bbs::{UUserID, Userec};
use crate::pttbbs::ptttype::PERM;
use crate::testutil::block_on;
use crate::testutil::fixture::api_var;
use crate::types::NanoTS;

async fn get_info_of(user_id: UUserID, is_over18: bool) -> GetUserInfoResult {
    let user = UserInfo {
        user_id,
        is_over18,
        ..Default::default()
    };
    let params = GetUserInfoParams::default();
    let context = TestRequest::get(GET_MY_USER_INFO_R, &params).context();
    let result = get_my_user_info(TEST_IP, &user, &params, &context).await;
    result.unwrap()
}

#[test]
fn test_get_my_user_info() {
    let _t = go_test!("TestGetMyUserInfo");
    let _state = setup_test();
    block_on(async {
        // the username differs from the user-id (genUsername assigns a random username),
        // so /user/me must look up the user by user-id.
        let user = Userec {
            username: "codingman.ab12".into(),
            ..api_var("testUserSYSOP_b")
        };
        let update_nano_ts = NanoTS(123456890000000000);
        deserialize_user_detail_and_update_db_for_test(&user, update_nano_ts).await;

        let result = get_info_of("SYSOP".into(), true).await;
        assert_eq!(result.user_id, "SYSOP");
        assert_eq!(result.username, "codingman.ab12");
        // the token owner gets the private fields.
        assert_eq!(result.realname, "CodingMan");
        assert_ne!(result.userlevel, PERM(0));
    });
}

#[test]
fn test_get_my_user_info_guest() {
    let _t = go_test!("TestGetMyUserInfo_guest");
    let _state = setup_test();
    let result = block_on(get_info_of(guest_id(), false));
    assert_eq!(result.user_id, guest_id());
}
