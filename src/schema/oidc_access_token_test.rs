use super::testinit::setup_test;
use super::*;
use crate::db::rdb_del;
use crate::go_test;
use crate::gocompat::Time;
use crate::testutil::block_on;

#[test]
fn test_oidc_token_not_found() {
    let _t = go_test!("TestOIDCTokenNotFound");
    let _state = setup_test();
    block_on(async {
        assert_eq!(get_oidc_access_token("not-exist").await, Err(ERR_NOT_FOUND));
        assert_eq!(
            get_oidc_refresh_token("not-exist").await,
            Err(ERR_NOT_FOUND)
        );
        assert_eq!(delete_oidc_access_token("not-exist").await, Ok(()));
    });
}

#[test]
fn test_get_oidc_access_tokens_by_subject_and_client_id_expired() {
    let _t = go_test!("TestGetOIDCAccessTokensBySubjectAndClientID_expired");
    let _state = setup_test();
    let new_token = |id: &str| OIDCAccessToken {
        id: id.to_string(),
        application_id: "app".to_string(),
        subject: "sub".to_string(),
        expiration: Time::from_unix(Time::now().unix() + 3600, 0),
        ..Default::default()
    };
    let expired = new_token("expired");
    let alive = new_token("alive");
    block_on(async {
        set_oidc_access_token(&expired).await.unwrap();
        set_oidc_access_token(&alive).await.unwrap();

        // the token expires in redis while its id stays in the subject/client set.
        let key = format!("{RDB_PREFIX_OIDC_OP_ACCESS_TOKEN}{}", expired.id);
        rdb_del(rdb(), &key).await.unwrap();

        let got = get_oidc_access_tokens_by_subject_and_client_id("sub", "app")
            .await
            .unwrap();
        let ids: Vec<&str> = got.iter().map(|token| token.id.as_str()).collect();
        assert_eq!(ids, ["alive"]);

        delete_oidc_access_token(&expired.id).await.unwrap();
    });
}
