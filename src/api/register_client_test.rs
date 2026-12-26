use axum::routing::post;

use super::testinit::{IS_TEST, TestRequest, setup_test};
use super::*;
use crate::gocompat::Slice;
use crate::oidc::oidc::{
    GRANT_TYPE_BEARER, GRANT_TYPE_CODE, GRANT_TYPE_REFRESH_TOKEN, RESPONSE_TYPE_CODE,
    RESPONSE_TYPE_ID_TOKEN, RESPONSE_TYPE_ID_TOKEN_ONLY,
};
use crate::oidc::op::{ACCESS_TOKEN_TYPE_JWT, APPLICATION_TYPE_NATIVE};
use crate::schema::{CLIENT_C, Client, ERR_NOT_FOUND, get_client};
use crate::testutil::block_on;
use crate::types::{CLIENT_TYPE_APP, CLIENT_TYPE_WEB, DEV, NanoTS, SERVICE_MODE};
use crate::{bson_m, go_test};

fn sysop() -> UserInfo {
    UserInfo {
        user_id: "SYSOP".into(),
        ..Default::default()
    }
}

async fn register(
    remote_addr: &str,
    params: &RegisterClientParams,
) -> ApiResult<RegisterClientResult> {
    let context = TestRequest::post(REGISTER_CLIENT_R, params).context();
    register_client(remote_addr, &sysop(), params, &context).await
}

#[test]
fn test_register_client() {
    let t = go_test!("TestRegisterClient");
    let _state = setup_test();
    let params = RegisterClientParams {
        client_id: "test_client_id".into(),
        ..Default::default()
    };
    t.run_async("", async {
        let result = register("localhost", &params).await;
        let expected = RegisterClientResult {
            token_user: "SYSOP".into(),
        };
        assert_eq!(result, Ok(expected));

        let query = bson_m! { "client_id" => "test_client_id".to_string() };
        let clients = CLIENT_C.get().find(&query, 0, None, None).await;
        let mut clients: Slice<Client> = clients.unwrap();
        for client in clients.iter_mut() {
            client.update_nano_ts = NanoTS(0);
        }
        let response_types = [
            RESPONSE_TYPE_CODE,
            RESPONSE_TYPE_ID_TOKEN,
            RESPONSE_TYPE_ID_TOKEN_ONLY,
        ];
        let grant_types = [GRANT_TYPE_BEARER, GRANT_TYPE_CODE, GRANT_TYPE_REFRESH_TOKEN];
        let expected = Client {
            client_id: "test_client_id".into(),
            remote_addr: "localhost".into(),
            the_application_type: APPLICATION_TYPE_NATIVE,
            the_access_token_type: ACCESS_TOKEN_TYPE_JWT,
            the_response_types: response_types.map(Into::into).into_iter().collect(),
            the_grant_types: grant_types.map(Into::into).into_iter().collect(),
            ..Default::default()
        };
        assert_eq!(clients, vec![expected].into());
    });
}

#[test]
fn test_register_client_wrapper() {
    let t = go_test!("TestRegisterClientWrapper");
    let _state = setup_test();
    let access_token_sysop = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJjbGkiOiJ7XCJjXCI6IFwidGVzdHdlYlwiLCBcInRcIjogMX0iLCJleHAiOjE5NDE5MjYxOTIsInN1YiI6IlNZU09QIn0.cs5tp85Y6ECeysMjW3o5HSX3HkTCVMgSsLQ3EHQuQkI";
    for (client_id, client_type) in [
        ("test_client_id_app", CLIENT_TYPE_APP),
        ("test_client_id_web", CLIENT_TYPE_WEB),
    ] {
        let params = RegisterClientParams {
            client_id: client_id.into(),
            client_type: client_type.into(),
            ..Default::default()
        };
        t.run_async("", async {
            let csrf_token = create_csrf_token().unwrap();
            let request = TestRequest::post(REGISTER_CLIENT_R, &params)
                .header("Authorization", &format!("bearer {access_token_sysop}"))
                .header("X-CSRFToken", &csrf_token)
                .header("Cookie", &format!("csrftoken={csrf_token}"));
            let response = request
                .send(REGISTER_CLIENT_R, post(register_client_wrapper))
                .await;
            assert_eq!(response.status, 200, "{}", response.body);

            let client = get_client(client_id).await.unwrap();
            assert_eq!(client.client_type, client_type);
        });
    }
}

#[test]
fn test_register_client_dev_mode_rejects_non_localhost() {
    let _t = go_test!("TestRegisterClient_devModeRejectsNonLocalhost");
    let _state = setup_test();
    SERVICE_MODE.set(DEV.into());
    IS_TEST.set(false);
    let params = RegisterClientParams {
        client_id: "test_client_id_dev".into(),
        client_type: CLIENT_TYPE_APP.into(),
        redirect_uris: vec!["https://evil.example/cb".to_string()].into(),
    };
    block_on(async {
        let result = register("203.0.113.1", &params).await;
        assert_eq!(result, Err(Failure::new(401, ERR_INVALID_REMOTE_ADDR)));

        let client = get_client("test_client_id_dev").await;
        assert_eq!(client, Err(ERR_NOT_FOUND));
    });
}

#[test]
fn test_register_client_existing() {
    let _t = go_test!("TestRegisterClient_existing");
    let _state = setup_test();
    let params = |redirect_uri: &str| RegisterClientParams {
        client_id: "test_client_id_existing".into(),
        client_type: CLIENT_TYPE_WEB.into(),
        redirect_uris: vec![redirect_uri.to_string()].into(),
    };
    block_on(async {
        let result = register("localhost", &params("https://good.example/cb")).await;
        assert!(result.is_ok());

        // re-registering must not replace the redirect_uris of the existing client.
        let result = register("localhost", &params("https://evil.example/cb")).await;
        assert_eq!(result, Err(Failure::new(409, ERR_ALREADY_EXISTS)));

        let client = get_client("test_client_id_existing").await.unwrap();
        let redirect_uris = vec!["https://good.example/cb".to_string()].into();
        assert_eq!(client.the_redirect_uris, redirect_uris);
    });
}
