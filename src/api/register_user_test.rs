use super::testinit::{TestRequest, setup_test, store_web_client, use_provider};
use super::*;
use crate::go_test;
use crate::gocompat::Duration;
use crate::schema::set_email_verification;
use crate::testutil::block_on;
use crate::types::FRONTEND_INIT_URL;

#[test]
fn test_register_user() {
    let t = go_test!("TestRegisterUser");
    let _state = setup_test();
    let _provider = use_provider();
    let params = block_on(async {
        store_web_client().await;
        let token = set_email_verification("test@ptt.test", Duration::from_secs(1)).await;
        RegisterUserParams {
            token: token.unwrap(),
        }
    });
    let context = TestRequest::get(REGISTER_USER_R, &params).context();
    t.run_async("", async {
        let user = UserInfo {
            user_id: guest_id(),
            ..Default::default()
        };
        let result = register_user("localhost", &user, &params, &context).await;
        assert_eq!(result, Ok(Redirect::to(FRONTEND_INIT_URL.get())));
    });
}
