use super::testinit::{
    TEST_IP, TestRequest, deserialize_user_detail_and_update_db_for_test, setup_test,
};
use super::*;
use crate::db::ERR_NO_DOCUMENTS;
use crate::go_test;
use crate::pttbbs::bbs::UUserID;
use crate::pttbbs::ptttype::PERM;
use crate::schema::set_user_is_government_id_over18;
use crate::testutil::block_on;
use crate::testutil::fixture::api_var;
use crate::types::{NanoTS, Time8};

async fn store_users() {
    let user = api_var("testUserSYSOP_b");
    let update_nano_ts = NanoTS(123456890000000000);
    deserialize_user_detail_and_update_db_for_test(&user, update_nano_ts).await;
    let user = api_var("testUserChhsiao123_b");
    let update_nano_ts = NanoTS(123456891000000000);
    deserialize_user_detail_and_update_db_for_test(&user, update_nano_ts).await;
}

async fn get_info(
    user_id: UUserID,
    is_over18: bool,
    username: &str,
) -> ApiResult<GetUserInfoResult> {
    let user = UserInfo {
        user_id,
        is_over18,
        ..Default::default()
    };
    let params = GetUserInfoParams::default();
    let path = GetUserInfoPath {
        username: username.into(),
    };
    let context = TestRequest::get("/user/SYSOP", &params).context();
    get_user_info(TEST_IP, &user, &params, &path, &context).await
}

#[test]
fn test_get_user_info() {
    let t = go_test!("TestGetUserInfo");
    let _state = setup_test();
    block_on(store_users());
    t.run_async("", async {
        let mut result = get_info("SYSOP".into(), true, "SYSOP").await.unwrap();
        result.update_ts = Time8(0);
        result.email_ts = Time8(0);
        assert_eq!(result, api_var("testUserInfoResult0"));
    });
}

#[test]
fn test_get_user_info_other_user() {
    let _t = go_test!("TestGetUserInfo_otherUser");
    let _state = setup_test();
    block_on(async {
        store_users().await;
        set_user_is_government_id_over18(&"SYSOP".into(), NanoTS(123456892000000000))
            .await
            .unwrap();

        // chhsiao123 is a normal user querying SYSOP.
        let result = get_info("chhsiao123".into(), true, "SYSOP").await.unwrap();
        assert_eq!(result.user_id, "SYSOP");
        assert_eq!(result.nickname, "神");

        assert_eq!(result.realname, "");
        assert!(!result.is_government_id);
        assert_eq!(result.last_ip, "");
        assert!(!result.over18);
        assert!(!result.invisible);
        assert_eq!(result.career, "");
        assert_eq!(result.role, 0);
        assert_eq!(result.userlevel, PERM(0));

        // the owner still sees everything.
        let result = get_info("SYSOP".into(), true, "SYSOP").await.unwrap();
        assert_eq!(result.realname, "CodingMan");
        assert!(result.over18);
        assert!(result.is_government_id);
        assert_eq!(result.career, "全景軟體");
        assert_ne!(result.userlevel, PERM(0));
    });
}

#[test]
fn test_get_user_info_not_found() {
    let _t = go_test!("TestGetUserInfo_notFound");
    let _state = setup_test();
    block_on(async {
        store_users().await;
        let result = get_info("SYSOP".into(), true, "nosuchuser").await;
        assert_eq!(result, Err(Failure::new(404, ERR_NO_DOCUMENTS)));
    });
}

#[test]
fn test_get_user_info_guest_queries_username() {
    let _t = go_test!("TestGetUserInfo_guestQueriesUsername");
    let _state = setup_test();
    block_on(async {
        store_users().await;
        // a guest gets the queried user's public info, not the guest's own info.
        let result = get_info(guest_id(), false, "SYSOP").await.unwrap();
        assert_eq!(result.user_id, "SYSOP");
        assert_eq!(result.nickname, "神");
        assert_eq!(result.realname, "");
        assert_eq!(result.userlevel, PERM(0));
    });
}
