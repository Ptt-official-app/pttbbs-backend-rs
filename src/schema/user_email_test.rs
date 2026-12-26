use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::testutil::{block_on, mongo_dbname};
use crate::types::NanoTS;

fn user_email(user_id: &str, email: &str) -> Option<UserEmail> {
    Some(UserEmail {
        user_id: user_id.into(),
        email: email.into(),
        update_nano_ts: NanoTS(1234567890000000000),
        create_nano_ts: NanoTS(1234567890000000000),
        ..Default::default()
    })
}

#[test]
fn test_create_user_email() {
    let t = go_test!("TestCreateUserEmail");
    let _state = setup_test();

    let expected0 = user_email("SYSOP", "test@ptt.test");
    let expected1 = user_email("SYSOP2", "test@ptt2.test");
    let duplicate = format!(
        "E11000 duplicate key error collection: {}.user_email index: user_id_1 dup key: {{ user_id: \"SYSOP\" }}",
        mongo_dbname()
    );
    let assert_duplicate = |result: crate::gocompat::error::Result<()>| {
        let text = result.unwrap_err().to_string();
        // Newer MongoDB versions prefix the message of the server.
        assert!(
            text.starts_with("write exception: write errors: ["),
            "{text}"
        );
        assert!(text.ends_with(&format!("{duplicate}]")), "{text}");
        assert_eq!(text.matches("E11000").count(), 1, "{text}");
    };

    let cases = [
        (
            "SYSOP-ptt",
            ("SYSOP", "test@ptt.test", 1234567890000000000),
            Some(Ok(())),
            &expected0,
            &expected0,
        ),
        (
            "SYSOP2-ptt2",
            ("SYSOP2", "test@ptt2.test", 1234567890000000000),
            Some(Ok(())),
            &expected1,
            &expected1,
        ),
        (
            "SYSOP-ptt2: not unique",
            ("SYSOP", "test@ptt2.test", 1234567890000000001),
            Some(Err(ERR_NO_CREATE)),
            &expected1,
            &expected0,
        ),
        (
            "SYSOP-ptt3: not unique",
            ("SYSOP", "test@ptt3.test", 1234589890000000002),
            None,
            &None,
            &expected0,
        ),
    ];
    for (name, (user_id, email, update_nano_ts), expected_result, by_email, by_user_id) in cases {
        t.run_async(name, async {
            let user_id = user_id.into();
            let result = create_user_email(&user_id, email, false, NanoTS(update_nano_ts)).await;
            match expected_result {
                Some(expected) => assert_eq!(result, expected),
                None => assert_duplicate(result),
            }
            assert_eq!(get_user_email_by_email(email).await.as_ref(), Ok(by_email));
            let got = get_user_email_by_user_id(&user_id).await;
            assert_eq!(got.as_ref(), Ok(by_user_id));
        });
    }
}

#[test]
fn test_update_user_email_is_set() {
    let t = go_test!("TestUpdateUserEmailIsSet");
    let _state = setup_test();

    block_on(create_user_email(
        &"SYSOP".into(),
        "test@ptt.test",
        false,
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
                update_user_email_is_default(&user_id.into(), email, true, update_nano_ts).await;
            assert_eq!(result, expected);
        });
    }
}
