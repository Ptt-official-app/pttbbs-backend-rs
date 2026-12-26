use axum::http::Method;
use axum::routing::post;

use super::testinit::{
    TEST_IP, TestRequest, deserialize_user_detail_and_update_db_for_test, setup_test,
    store_web_client, use_provider,
};
use super::*;
use crate::go_test;
use crate::gocompat::json;
use crate::oidc::oidc::AuthRequest;
use crate::oidcop::AUTH_CALLBACK_SECRET_PARAM;
use crate::schema::{
    OIDCAuthRequest, consume_auth_request_callback_secret, create_user_email, get_2fa,
    get_oidc_auth_request_by_request_id, reset_2fa_attempt, save_auth_request,
};
use crate::testutil::block_on;
use crate::testutil::fixture::api_var;
use crate::types::{MAX_2FA_ATTEMPT, NanoTS, WEB_CLIENT_ID};

const UPDATE_NANO_TS: NanoTS = NanoTS(123456890000000000);

fn sysop() -> UserInfo {
    UserInfo {
        user_id: "SYSOP".into(),
        is_over18: true,
        ..Default::default()
    }
}

fn context() -> Context {
    TestRequest::get(LOGIN_R, &NoParams::default()).context()
}

async fn store_sysop() {
    let user = api_var("testUserSYSOP_b");
    deserialize_user_detail_and_update_db_for_test(&user, UPDATE_NANO_TS).await;
    create_user_email(&"SYSOP".into(), "root@localhost.dev", false, UPDATE_NANO_TS)
        .await
        .unwrap();
}

/// Requests a verify code for `SYSOP`, and returns it.
async fn verify_code() -> String {
    let params = AttemptLoginParams {
        input: "SYSOP".into(),
    };
    let result = attempt_login(TEST_IP, &sysop(), &params, &context()).await;
    assert_eq!(result, Ok(AttemptLoginResult::default()));
    get_2fa(&"SYSOP".into()).await.unwrap().unwrap().token
}

async fn log_in_with(params: &LoginParams) -> ApiResult<LoginResult> {
    login("localhost", &sysop(), params, &context()).await
}

fn params(input: &str, verify_code: &str) -> LoginParams {
    LoginParams {
        input: input.into(),
        verify_code: verify_code.into(),
        ..Default::default()
    }
}

fn login_failed<R>() -> ApiResult<R> {
    Err(Failure::new(401, ERR_LOGIN_FAILED))
}

fn too_many_attempts<R>() -> ApiResult<R> {
    Err(Failure::new(429, ERR_TOO_MANY_ATTEMPTS))
}

#[test]
fn test_login() {
    let t = go_test!("TestLogin");
    let _state = setup_test();
    let _provider = use_provider();
    let params = block_on(async {
        store_sysop().await;
        store_web_client().await;
        LoginParams {
            client_id: "default_client_id".into(),
            client_secret: "test_client_secret".into(),
            ..params("SYSOP", &verify_code().await)
        }
    });
    t.run_async("", async {
        let result = log_in_with(&params).await.unwrap();
        assert!(!result.access_token.is_empty());
        assert!(!result.refresh_token.is_empty());
        let expected = LoginResult {
            username: "SYSOP".into(),
            token_type: "bearer".into(),
            access_expire_ts: result.access_expire_ts,
            refresh_expire_ts: 86400,
            access_token: result.access_token.clone(),
            refresh_token: result.refresh_token.clone(),
            redirect_uri: String::new(),
        };
        assert_eq!(result, expected);
    });
}

#[test]
fn test_login_wrapper() {
    let t = go_test!("TestLoginWrapper");
    let _state = setup_test();
    let _provider = use_provider();
    let params = block_on(async {
        store_sysop().await;
        store_web_client().await;
        LoginParams {
            client_id: "default_client_id".into(),
            client_secret: "test_client_secret".into(),
            ..params("SYSOP", &verify_code().await)
        }
    });
    t.run_async("", async {
        let request = TestRequest::post(LOGIN_R, &params);
        let response = request.send(LOGIN_R, post(login_wrapper)).await;
        assert_eq!(response.status, 200, "{}", response.body);
        assert_eq!(response.json::<LoginResult>().username, "SYSOP");
    });
}

/// Only a query string that is invalid too makes the request unreadable. Without one, the input is
/// empty.
#[test]
fn a_login_that_cannot_be_read_is_a_bad_request() {
    let _state = setup_test();
    for (target, status, body) in [
        (
            "/account/login?input=%zz",
            400,
            r#"{"Msg":"invalid URL escape \"%zz\"","tokenuser":""}"#,
        ),
        (LOGIN_R, 401, r#"{"Msg":"login failed","tokenuser":""}"#),
    ] {
        let request = TestRequest::new(Method::POST, target).body("{");
        let response = block_on(request.send(LOGIN_R, post(login_wrapper)));
        assert_eq!(response.status, status, "{target}");
        assert_eq!(response.body, body);
    }
}

#[test]
fn test_login_token_is_one_time_and_rate_limited() {
    let _t = go_test!("TestLoginTokenIsOneTimeAndRateLimited");
    let _state = setup_test();
    let _provider = use_provider();
    block_on(async {
        store_sysop().await;
        store_web_client().await;

        // 1. the token can be used only once.
        let code = verify_code().await;
        assert!(log_in_with(&params("SYSOP", &code)).await.is_ok());
        assert_eq!(log_in_with(&params("SYSOP", &code)).await, login_failed());

        // 2. too many wrong attempts invalidates the token, even with a new token.
        reset_2fa_attempt(&"SYSOP".into()).await.unwrap();
        let code = verify_code().await;
        for _ in 0..MAX_2FA_ATTEMPT.get() {
            assert_eq!(log_in_with(&params("SYSOP", "wrong")).await, login_failed());
        }
        assert_eq!(
            log_in_with(&params("SYSOP", &code)).await,
            too_many_attempts()
        );

        // requesting a new token does not reset the attempt counter.
        let code = verify_code().await;
        assert_eq!(
            log_in_with(&params("SYSOP", &code)).await,
            too_many_attempts()
        );
    });
}

#[test]
fn test_login_oidc_id_comes_from_login_request() {
    let _t = go_test!("TestLoginOIDCIDComesFromLoginRequest");
    let _state = setup_test();
    let _provider = use_provider();
    block_on(async {
        store_sysop().await;
        store_web_client().await;
        let request_id = "test-login-oidc-id";
        let auth_request = AuthRequest {
            client_id: WEB_CLIENT_ID.into(),
            ..Default::default()
        };
        let mut auth_request = OIDCAuthRequest::new(&auth_request, "");
        auth_request.id = request_id.into();
        save_auth_request(&auth_request).await.unwrap();

        let attempt_login_with = async |body: &str| {
            let mut params = AttemptLoginParams::default();
            json::from_slice(body.as_bytes(), &mut params).unwrap();
            reset_2fa_attempt(&"SYSOP".into()).await.unwrap();
            let result = attempt_login(TEST_IP, &sysop(), &params, &context()).await;
            assert_eq!(result, Ok(AttemptLoginResult::default()));
            get_2fa(&"SYSOP".into()).await.unwrap().unwrap().token
        };
        let log_in_with_oidc_id = async |code: &str, oidc_id: &str| {
            log_in_with(&LoginParams {
                oidc_id: oidc_id.into(),
                ..params("SYSOP", code)
            })
            .await
        };
        let is_done = async || {
            let stored = get_oidc_auth_request_by_request_id(request_id).await;
            stored.unwrap().done().await
        };
        let invalid_params = || Err(Failure::new(400, ERR_INVALID_PARAMS));

        // 1. an oidc_id sent to the unauthenticated attemptlogin must not be bound to the code.
        let body = format!(r#"{{"input":"SYSOP","oidc_id":"{request_id}"}}"#);
        let code = attempt_login_with(&body).await;
        let result = log_in_with(&params("SYSOP", &code)).await.unwrap();
        assert_eq!(result.redirect_uri, "");
        assert_ne!(result.access_token, "");
        assert!(!is_done().await);

        // 2. an unknown oidc_id is rejected and does not consume the code.
        let code = attempt_login_with(r#"{"input":"SYSOP"}"#).await;
        let result = log_in_with_oidc_id(&code, "no-such-request").await;
        assert_eq!(result, invalid_params());

        // 3. the oidc_id of the login request is the one that gets authenticated.
        let result = log_in_with_oidc_id(&code, request_id).await.unwrap();
        assert_ne!(result.redirect_uri, "");
        assert_eq!(result.access_token, "");
        assert!(is_done().await);

        // the redirect carries the one-time callback secret for this auth request.
        let (_, secret) = result
            .redirect_uri
            .split_once(&format!("{AUTH_CALLBACK_SECRET_PARAM}="))
            .unwrap();
        let secret = secret.split('&').next().unwrap();
        assert_eq!(
            consume_auth_request_callback_secret(request_id, secret).await,
            Ok(true)
        );

        // 4. an auth request that is already logged in cannot be logged in again (re-bound).
        let code = attempt_login_with(r#"{"input":"SYSOP"}"#).await;
        let result = log_in_with_oidc_id(&code, request_id).await;
        assert_eq!(result, invalid_params());
    });
}

#[test]
fn test_login_does_not_reveal_account_existence() {
    let t = go_test!("TestLoginDoesNotRevealAccountExistence");
    let _state = setup_test();
    block_on(store_sysop());
    let tests = [
        ("unknown username", "no_such_user"),
        ("unknown email", "nobody@localhost.dev"),
        ("existing username, wrong code", "SYSOP"),
        ("existing email, wrong code", "root@localhost.dev"),
    ];
    for (name, input) in tests {
        t.run_async(name, async {
            reset_2fa_attempt(&"SYSOP".into()).await.unwrap();
            assert_eq!(log_in_with(&params(input, "wrong")).await, login_failed());
        });
    }

    // the attempt limit applies to unknown and existing accounts alike.
    for (name, input) in tests {
        t.run_async(&format!("{name}, too many attempts"), async {
            reset_2fa_attempt(&"SYSOP".into()).await.unwrap();
            reset_2fa_attempt(&input.into()).await.unwrap();
            for _ in 0..MAX_2FA_ATTEMPT.get() {
                assert_eq!(log_in_with(&params(input, "wrong")).await, login_failed());
            }
            assert_eq!(
                log_in_with(&params(input, "wrong")).await,
                too_many_attempts()
            );
        });
    }
}
