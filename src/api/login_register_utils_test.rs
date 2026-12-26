use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::gocompat::Duration;
use crate::pttbbs::bbs::UUserID;
use crate::schema::set_2fa;
use crate::testutil::{block_on, serial};
use crate::types::{
    ATTEMPT_REGISTER_USER_TEMPLATE_CONTENT, ATTEMPT_REGISTER_USER_TITLE, REGISTER_USER_URL,
};

#[test]
fn test_gen_2fa_token() {
    let t = go_test!("Test_gen2FAToken");
    let _serial = serial();
    t.run("", || assert_eq!(gen_2fa_token().unwrap().len(), 6));
}

#[test]
fn test_gen_email_verification_token_and_send_email() {
    let t = go_test!("Test_genEmailVerificationTokenAndSendEmail");
    let _state = setup_test();
    t.run_async("", async {
        gen_email_verification_token_and_send_email(
            "test@test.dev",
            &ATTEMPT_REGISTER_USER_TITLE.get(),
            &REGISTER_USER_URL.get(),
            &ATTEMPT_REGISTER_USER_TEMPLATE_CONTENT.get(),
        )
        .await
        .unwrap();
    });
}

async fn store_2fa_token(user_id: &UUserID) {
    let email = "test@test.dev";
    set_2fa(user_id, email, "123456", Duration::from_secs(60))
        .await
        .unwrap();
}

#[test]
fn a_2fa_token_can_be_used_once() {
    let _state = setup_test();
    block_on(async {
        let user_id = "SYSOP".into();
        store_2fa_token(&user_id).await;
        for wrong in ["", "12345", "1234567", "123457"] {
            assert_eq!(
                check_2fa_token(&user_id, wrong).await,
                Err(ERR_INVALID_TOKEN)
            );
        }
        assert_eq!(check_2fa_token(&user_id, "123456").await, Ok(()));
        assert_eq!(
            check_2fa_token(&user_id, "123456").await,
            Err(ERR_INVALID_TOKEN)
        );

        store_2fa_token(&user_id).await;
        for _ in 0..4 {
            assert_eq!(check_2fa_token(&user_id, "0").await, Err(ERR_INVALID_TOKEN));
        }
    });
}

#[test]
fn the_sixth_attempt_takes_the_2fa_token_away() {
    let _state = setup_test();
    block_on(async {
        let user_id = "SYSOP".into();
        store_2fa_token(&user_id).await;
        for _ in 0..5 {
            assert_eq!(check_2fa_token(&user_id, "0").await, Err(ERR_INVALID_TOKEN));
        }
        let refused = Err(ERR_TOO_MANY_ATTEMPTS);
        assert_eq!(check_2fa_token(&user_id, "123456").await, refused);
        assert!(crate::schema::get_2fa(&user_id).await.is_err());
    });
}
