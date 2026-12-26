use super::testinit::setup_test;
use super::*;
use crate::bson_m;
use crate::go_test;
use crate::testutil::block_on;

fn user(user_id: &str, username: &str, over18: bool) -> UserUsernameOver18 {
    UserUsernameOver18 {
        user_id: user_id.into(),
        username: username.into(),
        over18,
    }
}

#[test]
fn test_get_user_username_over18_by_username() {
    let t = go_test!("TestGetUserUsernameOver18ByUsername");
    let _state = setup_test();

    let over18 = user("over18user", "over18name", true);
    let not_over18 = user("minoruser", "minorname", false);
    for each in [&over18, &not_over18] {
        let query = bson_m! { USER_USER_ID_B => each.user_id };
        block_on(USER_C.get().create_only(&query, each)).unwrap();
    }

    for (name, username, expected) in [
        ("over18", "over18name", Some(over18)),
        ("not over18", "minorname", Some(not_over18)),
        ("not found", "nobody", None),
    ] {
        t.run_async(name, async {
            let got = get_user_username_over18_by_username(username).await;
            assert_eq!(got, Ok(expected));
        });
    }
}
