//! Compares the responses of the wrappers with those that `tools/export-fixtures api` has recorded.

use axum::http::Method;
use axum::http::header::CONTENT_LENGTH;
use axum::response::Response;
use axum::routing::any;
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use serde::Deserialize;

use super::testinit::{TestRequest, TestResponse, use_provider};
use super::*;
use crate::go_struct;
use crate::gocompat::error::Error;
use crate::gocompat::{Duration, Slice};
use crate::oidcop::PROVIDER;
use crate::pttbbs::bbs::UUserID;
use crate::schema::{
    Client, USER_VISIT_C, UserDetail, UserVisit, delete_oidc_access_token, get_oidc_access_token,
    set_oidc_access_token, update_client, update_user_detail,
};
use crate::testutil::block_on;
use crate::testutil::fixture::json as fixture;
use crate::types::{CLIENT_TYPE_APP, PRODUCTION, SERVICE_MODE, WEB_CLIENT_ID};
use crate::{bson_m, db, schema, types, utils};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct WrapperParams {
        pub act: String => Act json:"act" form:"act";
        pub to: String => To json:"to" form:"to";
        pub max: isize => Max json:"max" form:"max";
        pub name: String => Name json:"name" form:"name" binding:"required";
        pub ids: Slice<String> => IDs json:"ids" form:"ids";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct WrapperPath {
        pub bid: String => BID uri:"bid" binding:"required";
        pub n: isize => N uri:"n";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct WrapperResult {
        pub remote_addr: String => RemoteAddr json:"remote_addr";
        pub user_id: UUserID => UserID json:"user_id";
        pub is_over18: bool => IsOver18 json:"over18";
        pub params: Option<WrapperParams> => Params json:"params";
        pub path: Option<WrapperPath> => Path json:"path";
    }
}

#[derive(Deserialize)]
struct Case {
    wrapper: String,
    route: String,
    method: String,
    target: String,
    remote_addr: String,
    mode: String,
    headers: Vec<(String, String)>,
    body: String,

    status: u16,
    response_headers: Vec<(String, String)>,
    response_body: String,
    visits: Vec<String>,
}

const SOME_ERROR: Error = Error::new(r#"some "error" <&> 中文"#);

/// `rustAct`. The result is `None` where that of Go is nil.
fn act(params: &WrapperParams, c: &Context) -> ApiResult<bool> {
    let (act, is_nil) = match params.act.strip_prefix("nil:") {
        Some(act) => (act, true),
        None => (&*params.act, false),
    };
    match act {
        "" => Ok(true),
        "null" => Ok(false),
        "error with 200" => Err(Failure::new(200, SOME_ERROR)),
        "cookies" => {
            set_cookie(c, "token", "a b?&=%中", Duration::from_secs(90), true);
            set_cookie(c, "csrftoken", "x", Duration(1_500_000_000), false);
            remove_cookie(c, "over18", true);
            Ok(true)
        }
        "cookies and error" => {
            set_cookie(c, "token", "x", Duration::from_secs(90), true);
            Err(Failure::new(403, SOME_ERROR))
        }
        status_code => {
            let invalid = || format!("strconv.Atoi: parsing {status_code:?}: invalid syntax");
            let parsed = status_code.parse();
            Err(Failure {
                status_code: parsed
                    .map_err(|_| Error::from_display(invalid()))
                    .or_fail(400)?,
                error: (!is_nil).then_some(SOME_ERROR),
            })
        }
    }
}

async fn handler(
    remote_addr: &str,
    user: &UserInfo,
    params: &WrapperParams,
    c: &Context,
) -> ApiResult<Option<WrapperResult>> {
    result(remote_addr, user, params, None, c)
}

async fn path_handler(
    remote_addr: &str,
    user: &UserInfo,
    params: &WrapperParams,
    path: &WrapperPath,
    c: &Context,
) -> ApiResult<Option<WrapperResult>> {
    result(remote_addr, user, params, Some(path.clone()), c)
}

fn result(
    remote_addr: &str,
    user: &UserInfo,
    params: &WrapperParams,
    path: Option<WrapperPath>,
    c: &Context,
) -> ApiResult<Option<WrapperResult>> {
    let has_result = act(params, c)?;
    Ok(has_result.then(|| WrapperResult {
        remote_addr: remote_addr.to_string(),
        user_id: user.user_id.clone(),
        is_over18: user.is_over18,
        params: Some(params.clone()),
        path,
    }))
}

async fn redirect(_: &str, _: &UserInfo, params: &WrapperParams, c: &Context) -> RedirectResult {
    let path = params.to.clone();
    if params.act == "error" {
        return Ok(Redirect {
            path,
            error: Some(SOME_ERROR),
        });
    }
    match act(params, c) {
        Ok(_) => Ok(Redirect::to(path)),
        Err(failure) if failure.status_code == 200 => Ok(Redirect::to(path)),
        Err(failure) => Err(failure),
    }
}

async fn path_redirect(
    remote_addr: &str,
    user: &UserInfo,
    params: &WrapperParams,
    _: &WrapperPath,
    c: &Context,
) -> RedirectResult {
    redirect(remote_addr, user, params, c).await
}

async fn wrap(name: &str, request: ApiRequest) -> Response {
    let params = WrapperParams {
        max: 7,
        ..Default::default()
    };
    let path = WrapperPath::default();
    match name {
        "JSON" => json(handler, params, request).await,
        "Form" => form(handler, params, request).await,
        "FormJSON" => form_json(handler, params, request).await,
        "FormLogout" => form_logout(handler, params, request).await,
        "Query" => query(handler, params, request).await,
        "PathQuery" => path_query(path_handler, params, path, request).await,
        "RedirectQuery" => redirect_query(redirect, params, request).await,
        "RedirectFormJSON" => redirect_form_json(redirect, params, request).await,
        "LoginRequiredJSON" => login_required_json(handler, params, request).await,
        "LoginRequiredQuery" => login_required_query(handler, params, request).await,
        "LoginRequiredPathJSON" => {
            login_required_path_json(path_handler, params, path, request).await
        }
        "LoginRequiredPathQuery" => {
            login_required_path_query(path_handler, params, path, request).await
        }
        "LoginRequiredRedirectPathQuery" => {
            login_required_redirect_path_query(path_redirect, params, path, request).await
        }
        "Options" => options_wrapper(request).await,
        "Index" => index_wrapper(request).await,
        _ => panic!("{name}"),
    }
}

/// `rustSetup`. Unlike the state of [`testinit::setup_test`], cookies are set and remote addresses
/// are checked. The fields end in this order.
struct ServiceState {
    _schema: schema::testinit::TestState,
    _utils: utils::BackendGuard,
    _db: db::testinit::TestState,
    _types: types::testinit::TestState,
}

fn set_up_service() -> ServiceState {
    let types = types::testinit::set_is_test();
    let db = db::testinit::set_is_test();
    let utils = utils::testinit::set_is_test();
    SERVICE_MODE.set(PRODUCTION.into());
    ServiceState {
        _schema: schema::testinit::set_is_test(),
        _utils: utils,
        _db: db,
        _types: types,
    }
}

impl Drop for ServiceState {
    fn drop(&mut self) {
        SERVICE_MODE.reset();
    }
}

/// `rustTokens`
async fn tokens() -> Vec<(&'static str, String)> {
    let create = async |username, client_id| {
        let tokens = gen_access_and_refresh_tokens(username, client_id, "").await;
        tokens.unwrap().access_token
    };
    let token_id = |access_token: &str| {
        let claims = PROVIDER.get().unwrap().verify_access_token(access_token);
        claims.unwrap().jwt_id
    };
    let revoked = create("SYSOP", WEB_CLIENT_ID).await;
    delete_oidc_access_token(&token_id(&revoked)).await.unwrap();

    let other_subject = create("SYSOP", WEB_CLIENT_ID).await;
    let id = token_id(&other_subject);
    let mut stored = get_oidc_access_token(&id).await.unwrap().unwrap();
    delete_oidc_access_token(&id).await.unwrap();
    stored.subject = "somebody".to_string();
    set_oidc_access_token(&stored).await.unwrap();

    let null = create("SYSOP", WEB_CLIENT_ID).await;
    let id = token_id(&null);
    delete_oidc_access_token(&id).await.unwrap();
    schema::testinit::store_null_access_token(&id).await;

    vec![
        ("{web}", create("SYSOP", WEB_CLIENT_ID).await),
        ("{app}", create("SYSOP", "an app").await),
        ("{child}", create("child", WEB_CLIENT_ID).await),
        ("{no user}", create("nobody", WEB_CLIENT_ID).await),
        ("{revoked}", revoked),
        ("{other subject}", other_subject),
        ("{null}", null),
        ("{guest}", create("guest", WEB_CLIENT_ID).await),
    ]
}

/// The actions of the visits, which are removed.
async fn take_user_visits() -> Vec<String> {
    let collection = USER_VISIT_C.get();
    let visits: Slice<UserVisit> = collection.find(&bson_m! {}, 0, None, None).await.unwrap();
    if visits.is_empty() {
        return Vec::new();
    }
    let everything = bson_m! { "_id" => bson_m! { "$exists" => true } };
    collection.remove(&everything).await.unwrap();
    let actions = visits.iter();
    actions
        .map(|each| format!("{} {}", each.user_id, each.action))
        .collect()
}

/// gin takes it from the header, since it trusts every proxy without a config.
fn client_ip(case: &Case) -> String {
    let forwarded = case
        .headers
        .iter()
        .find(|(name, _)| name == "X-Forwarded-For");
    match forwarded {
        Some((_, value)) => value.clone(),
        None => match case.remote_addr.parse::<std::net::SocketAddr>() {
            Ok(address) => address.ip().to_string(),
            Err(_) => String::new(),
        },
    }
}

/// Without the length, which the server of Go adds after the recorder.
pub(super) fn sorted_headers(response: &TestResponse) -> Vec<(String, String)> {
    let headers = response.headers.iter();
    let headers = headers.filter(|(name, _)| *name != CONTENT_LENGTH);
    let headers = headers.map(|(name, value)| (name.to_string(), value.to_str().unwrap().into()));
    let mut headers: Vec<(String, String)> = headers.collect();
    headers.sort_by(|a, b| a.0.cmp(&b.0));
    headers
}

#[test]
fn the_wrappers_answer_like_go() {
    let _state = set_up_service();
    let _provider = use_provider();
    let cases: Vec<Case> = fixture("api/wrappers.json");
    assert!(cases.len() > 1000);
    block_on(async {
        for (username, over18) in [("SYSOP", true), ("child", false), ("guest", true)] {
            let user = UserDetail {
                user_id: username.into(),
                username: username.to_string(),
                over18,
                ..Default::default()
            };
            update_user_detail(&user).await.unwrap();
        }
        for client_id in [WEB_CLIENT_ID, "an app"] {
            let client_type = CLIENT_TYPE_APP.into();
            let client = Client::new(client_id.into(), client_type, Slice::default(), "".into());
            update_client(&client).await.unwrap();
        }
        let tokens = tokens().await;

        let mut differences = Vec::new();
        for (idx, case) in cases.iter().enumerate() {
            SERVICE_MODE.set((&*case.mode).into());
            let method: Method = case.method.parse().unwrap();
            let mut request = TestRequest::new(method, &case.target)
                .body(BASE64_STANDARD.decode(&case.body).unwrap())
                .client_ip(&client_ip(case));
            for (name, value) in &case.headers {
                let value = tokens.iter().fold(value.clone(), |value, (name, token)| {
                    value.replace(name, token)
                });
                request = request.header(name, &value);
            }
            let wrapper = case.wrapper.clone();
            let route = any(|request: ApiRequest| async move { wrap(&wrapper, request).await });
            let response = request.send(&case.route, route).await;

            let got = (
                response.status.as_u16(),
                sorted_headers(&response),
                &response.body,
                take_user_visits().await,
            );
            let headers = case.response_headers.iter().map(|(name, value)| {
                // The server of Go does this after the recorder.
                (name.clone(), value.replace('\n', " "))
            });
            let (status, headers) = (case.status, headers.collect());
            let want = (status, headers, &case.response_body, case.visits.clone());
            if got != want {
                let body = BASE64_STANDARD.decode(&case.body).unwrap();
                differences.push(format!(
                    "{idx} {} {} {:?} {:?}\n  got  {got:?}\n  want {want:?}",
                    case.wrapper,
                    case.target,
                    case.headers,
                    String::from_utf8_lossy(&body),
                ));
            }
        }
        let shown = differences.iter().take(10).cloned().collect::<Vec<_>>();
        let number = differences.len();
        assert!(
            differences.is_empty(),
            "{number} differ:\n{}",
            shown.join("\n")
        );
    });
}

#[derive(Deserialize)]
struct ContentCase {
    filename: String,
    content: String,
    cookie: String,
    max_age: isize,

    status: u16,
    headers: Vec<(String, String)>,
    body: String,
}

/// Writes the file of a case, unless its name says that there is none.
fn write_content(directory: &std::path::Path, case: &ContentCase) -> String {
    let filename = format!("{}/{}", directory.display(), case.filename);
    if let Some(filename) = filename.strip_suffix('/') {
        std::fs::create_dir_all(filename).unwrap();
        return filename.to_string();
    }
    if case.filename != "missing.html" {
        std::fs::write(&filename, &case.content).unwrap();
    }
    filename
}

#[test]
fn a_page_with_a_csrf_token_is_like_that_of_go() {
    let _state = set_up_service();
    let directory = std::env::temp_dir().join(format!("pttbbs-content-{}", std::process::id()));
    std::fs::create_dir_all(directory.join("a.b")).unwrap();
    let cases: Vec<ContentCase> = fixture("api/content.json");
    assert!(cases.len() > 80);
    for case in &cases {
        let filename = write_content(&directory, case);
        let mut request = TestRequest::new(Method::GET, "/");
        if !case.cookie.is_empty() {
            request = request.header("Cookie", &format!("csrftoken={}", case.cookie));
        }
        let c = request.context();
        let response = block_on(process_csrf_content(&filename, case.max_age, &c));
        let response = block_on(TestResponse::read(response));

        let cookie = response.header("set-cookie").strip_prefix("csrftoken=");
        let token = cookie.map_or("no new token", |cookie| cookie.split(';').next().unwrap());
        let hide = |text: &str| text.replace(token, "{token}");
        let headers = sorted_headers(&response).into_iter();
        let headers: Vec<_> = headers.map(|(name, value)| (name, hide(&value))).collect();
        let got = (response.status.as_u16(), headers, hide(&response.body));
        let want = (case.status, case.headers.clone(), case.body.clone());
        let name = format!("{} {:?} {:?}", case.filename, case.cookie, case.content);
        assert_eq!(got, want, "{name}");
    }
    std::fs::remove_dir_all(&directory).unwrap();
}
