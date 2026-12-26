use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::testutil::block_on;
use crate::types::NanoTS;

#[test]
fn test_create_user_id_email() {
    let t = go_test!("TestCreateUserIDEmail");
    let _state = setup_test();

    let cases = [
        ("SYSOP-ptt", "SYSOP", "test@ptt.test", 1234567890000000000),
        (
            "SYSOP2-ptt2",
            "SYSOP2",
            "test@ptt2.test",
            1234567890000000000,
        ),
        (
            "SYSOP-ptt3: not expired",
            "SYSOP",
            "test@ptt3.test",
            1234589890000000000,
        ),
    ];
    for (name, user_id, email, update_nano_ts) in cases {
        t.run_async(name, async {
            let update_nano_ts = NanoTS(update_nano_ts);
            let expected = Some(UserIDEmail {
                user_id: user_id.into(),
                id_email: email.into(),
                is_set: false,
                update_nano_ts,
            });
            let user_id = user_id.into();
            let result = create_user_id_email(&user_id, email, update_nano_ts).await;
            assert_eq!(result, Ok(()));
            let got = get_user_id_email_by_email(email, update_nano_ts).await;
            assert_eq!(got.as_ref(), Ok(&expected));
            let got = get_user_id_email_by_user_id(&user_id, update_nano_ts).await;
            assert_eq!(got.as_ref(), Ok(&expected));
        });
    }
}

#[test]
fn test_update_user_id_email_is_set() {
    let t = go_test!("TestUpdateUserIDEmailIsSet");
    let _state = setup_test();

    block_on(create_user_id_email(
        &"SYSOP".into(),
        "test@ptt.test",
        NanoTS(1234567890000000),
    ))
    .unwrap();
    let cases = [
        ("SYSOP", "test@ptt.test", 1234567890000000001, Ok(())),
        (
            "SYSOP",
            "test@ptt2.test",
            1234567890000000002,
            Err(ERR_NO_MATCH),
        ),
        (
            "SYSOP2",
            "test@ptt.test",
            1234567890000000003,
            Err(ERR_NO_MATCH),
        ),
    ];
    for (user_id, email, update_nano_ts, expected) in cases {
        t.run_async("", async {
            let update_nano_ts = NanoTS(update_nano_ts);
            let result =
                update_user_id_email_is_set(&user_id.into(), email, true, update_nano_ts).await;
            assert_eq!(result, expected);
        });
    }
}
