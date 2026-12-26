use std::sync::Arc;

use axum::body::{Body, to_bytes};
use axum::http::header::{AUTHORIZATION, CONTENT_TYPE, LOCATION};
use axum::http::{Request, StatusCode};

use super::op::response::Response;
use super::op::storage::TokenRequest;
use super::server::Provider;
use super::testinit::setup_test;
use super::*;
use crate::db::{ERR_RDB_ALREADY_EXISTS, REDIS_TIMEOUT_MILLI_TS};
use crate::go_test;
use crate::gocompat::Duration;
use crate::gocompat::binding::parse_query;
use crate::gocompat::query::query_escape;
use crate::oidc::oidc::{AuthRequest, RESPONSE_TYPE_CODE, SCOPE_OPEN_ID};
use crate::oidc::op::ACCESS_TOKEN_TYPE_JWT;
use crate::schema::{self, Client, OIDCAuthRequest};
use crate::testutil::{block_on, poll_once_and_drop, redis_connection, spawn, wait_until};
use crate::types::{CLIENT_TYPE_APP, OIDC_OP_ISSUER};

async fn get(provider: &Arc<Provider>, target: &str) -> Response {
    let request = Request::get(target).body(Body::empty()).unwrap();
    handle(provider.clone(), request).await
}

#[test]
fn test_auth_callback_url() {
    let _t = go_test!("TestAUTH_CALLBACK_URL");
    let _state = setup_test();

    let provider = new_provider().unwrap();

    let got = auth_callback_url("req-1", "secret-1");
    let issuer = OIDC_OP_ISSUER.get();
    assert_eq!(
        got,
        format!("{issuer}/api/oidc/auth/callback?id=req-1&s=secret-1")
    );

    // the returned URL must be served by the handler of the OP.
    let target = got.strip_prefix(&issuer).unwrap();
    let response = block_on(get(&provider, target));
    // Nobody has logged in, so the secret is unknown.
    assert_eq!(response.status(), StatusCode::FORBIDDEN);

    PROVIDER.reset();
}

#[test]
fn test_require_auth_callback_secret() {
    let _t = go_test!("TestRequireAuthCallbackSecret");
    let _state = setup_test();

    let provider = new_provider().unwrap();

    const CLIENT_ID: &str = "test-callback-secret-client";
    const REDIRECT_URI: &str = "https://rp.example/callback";
    block_on(async {
        let client = Client::new(
            CLIENT_ID.to_string(),
            CLIENT_TYPE_APP.into(),
            vec![REDIRECT_URI.to_string()].into(),
            "127.0.0.1".to_string(),
        );
        schema::update_client(&client).await.unwrap();

        let mut auth_req = OIDCAuthRequest::new(
            &AuthRequest {
                client_id: CLIENT_ID.to_string(),
                redirect_uri: REDIRECT_URI.to_string(),
                response_type: RESPONSE_TYPE_CODE.into(),
                scopes: vec![SCOPE_OPEN_ID.to_string()].into(),
                ..Default::default()
            },
            "",
        );
        auth_req.id = "test-callback-secret".to_string();
        schema::save_auth_request(&auth_req).await.unwrap();
        let auth_req_id = auth_req.id.as_str();

        let secret = schema::set_auth_request_is_auth(auth_req_id, "SYSOP")
            .await
            .unwrap();

        let callback = async |raw_query: String| {
            get(&provider, &format!("{AUTH_CALLBACK_PATH}?{raw_query}")).await
        };

        // whoever only knows the auth request id cannot reach the callback.
        let response = callback(format!("id={auth_req_id}")).await;
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        let response = callback(format!("id={auth_req_id}&s=wrong")).await;
        assert_eq!(response.status(), StatusCode::FORBIDDEN);

        // a valid secret must not be usable for another auth request id given in the POST body,
        // which the provider reads before the query.
        let other_req_id = "test-callback-secret-other";
        let other_secret = schema::set_auth_request_is_auth(other_req_id, "SYSOP")
            .await
            .unwrap();
        let other_secret = query_escape(&other_secret);
        let request = Request::post(format!(
            "{AUTH_CALLBACK_PATH}?id={other_req_id}&s={other_secret}"
        ))
        .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(format!("id={auth_req_id}")))
        .unwrap();
        let response = handle(provider.clone(), request).await;
        assert_eq!(response.status(), StatusCode::FORBIDDEN);

        // the secret returned by login passes the check once, and the OP redirects with the code.
        let query = format!("id={auth_req_id}&s={}", query_escape(&secret));
        let response = callback(query.clone()).await;
        assert_eq!(response.status(), StatusCode::FOUND);
        let location = response.headers()[LOCATION].to_str().unwrap();
        let (redirect_uri, params) = location.split_once('?').unwrap();
        assert_eq!(redirect_uri, REDIRECT_URI);
        let (params, _) = parse_query(params.as_bytes());
        assert_ne!(params["code"][0], "");
        assert_eq!(callback(query).await.status(), StatusCode::FORBIDDEN);

        // other OP endpoints are not affected.
        let keys = get(&provider, "/api/oidc/keys").await;
        assert_eq!(keys.status(), StatusCode::OK);

        // an auth request that is already logged in cannot be re-bound to another user.
        let again = schema::set_auth_request_is_auth(auth_req_id, "attacker").await;
        assert_eq!(again.unwrap_err(), ERR_RDB_ALREADY_EXISTS);

        // The guard empties the databases.
    });

    PROVIDER.reset();
}

/// An auth request of a user who has logged in, and the target of its callback.
async fn logged_in(id: &str) -> String {
    let uris = vec!["https://rp.example/callback".to_string()].into();
    let client = Client::new(
        "app".to_string(),
        CLIENT_TYPE_APP.into(),
        uris,
        String::new(),
    );
    schema::update_client(&client).await.unwrap();
    let auth_req = AuthRequest {
        client_id: "app".to_string(),
        redirect_uri: "https://rp.example/callback".to_string(),
        response_type: RESPONSE_TYPE_CODE.into(),
        ..Default::default()
    };
    let mut auth_req = OIDCAuthRequest::new(&auth_req, "");
    auth_req.id = id.to_string();
    schema::save_auth_request(&auth_req).await.unwrap();
    let secret = schema::set_auth_request_is_auth(id, "SYSOP").await.unwrap();
    format!("{AUTH_CALLBACK_PATH}?id={id}&s={secret}")
}

async fn has_code() -> bool {
    let mut redis = redis_connection().await;
    let mut keys = redis::cmd("KEYS");
    let keys = keys.arg(format!("{}*", schema::RDB_PREFIX_OIDC_OP_CHALLENGE));
    let keys: Vec<String> = keys.query_async(&mut redis).await.unwrap();
    !keys.is_empty()
}

/// The secret is used up at once, so the browser could not try it again.
#[test]
fn a_request_is_handled_to_its_end_when_the_client_goes_away() {
    let _state = setup_test();
    let provider = new_provider().unwrap();
    block_on(async {
        let target = logged_in("req-1").await;
        assert!(!has_code().await);
        poll_once_and_drop(get(&provider, &target)).await;
        wait_until(has_code).await;
    });
    PROVIDER.reset();
}

#[test]
fn a_callback_whose_form_cannot_be_read_does_not_use_up_the_secret() {
    let _state = setup_test();
    let provider = new_provider().unwrap();
    block_on(async {
        let target = logged_in("req-1").await;
        let parts = [Ok("a="), Err(std::io::Error::other("cut"))];
        let body = Body::from_stream(tonic::codegen::tokio_stream::iter(parts));
        let request = Request::post(&target)
            .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(body)
            .unwrap();
        let response = handle(provider.clone(), request).await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let response = get(&provider, &target).await;
        assert_eq!(response.status(), StatusCode::FOUND);
    });
    PROVIDER.reset();
}

#[test]
fn a_callback_is_refused_when_redis_fails() {
    let _state = setup_test();
    let provider = new_provider().unwrap();
    block_on(async {
        let target = logged_in("req-1").await;
        let timeout = REDIS_TIMEOUT_MILLI_TS.replace(Duration(0));
        let response = get(&provider, &target).await;
        REDIS_TIMEOUT_MILLI_TS.set(timeout);
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert!(response.headers().is_empty());
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert_eq!(body, "");
        assert!(!has_code().await);
    });
    PROVIDER.reset();
}

#[test]
fn a_panic_reaches_the_server() {
    let _state = setup_test();
    let provider = new_provider().unwrap();
    let served = spawn(async move {
        logged_in("req-1").await;
        let client = schema::get_client("app").await.unwrap();
        let mut auth_req = OIDCAuthRequest::new_by_username("SYSOP", "app");
        let auth_req = TokenRequest::Auth(&mut auth_req);
        let kind = ACCESS_TOKEN_TYPE_JWT;
        let created = provider.create_access_token(auth_req, kind, &client, "");
        let token = created.await.unwrap().access_token;
        // Now every token is stored as null.
        let mut redis = redis_connection().await;
        let mut keys = redis::cmd("KEYS");
        let keys = keys.arg(format!("{}*", schema::RDB_PREFIX_OIDC_OP_ACCESS_TOKEN));
        let keys: Vec<String> = keys.query_async(&mut redis).await.unwrap();
        for key in keys {
            let mut set = redis::cmd("SET");
            let set = set.arg(key).arg("null");
            let () = set.query_async(&mut redis).await.unwrap();
        }
        let request =
            Request::get("/api/oidc/user").header(AUTHORIZATION, format!("Bearer {token}"));
        handle(provider, request.body(Body::empty()).unwrap()).await
    });
    let error = block_on(served).unwrap_err().into_panic();
    let message = error.downcast_ref::<&str>().unwrap();
    assert_eq!(*message, "the access token is stored as null");
    PROVIDER.reset();
}
