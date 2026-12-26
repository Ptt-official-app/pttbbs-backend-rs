use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::pttbbs::api::{CONTEXT_CHANGE_EMAIL, create_email_token};
use crate::types::{EMAIL_TOKEN_NAME, EMAILTOKEN_TEMPLATE_CONTENT};

#[test]
fn test_serialize_email_token() {
    let t = go_test!("Test_serializeEmailToken");
    let _state = setup_test();
    let user_id = "SYSOP".into();
    let jwt = create_email_token(&user_id, "", "test@ptt.test", CONTEXT_CHANGE_EMAIL).unwrap();
    t.run("", || {
        let got = serialize_email_token(
            "test@ptt.test",
            &user_id,
            &jwt,
            CHANGE_EMAIL_R,
            &EMAILTOKEN_TEMPLATE_CONTENT.get(),
        );
        let token_name = EMAIL_TOKEN_NAME.get();
        assert_eq!(
            got,
            format!(
                "test@ptt.test, SYSOP, http://localhost:3457/bbs/user/SYSOP/changeemail?{token_name}={jwt}"
            )
        );
    });
}
