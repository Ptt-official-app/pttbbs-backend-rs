//! Requests to the OpenID provider with its real storage, compared with the Go version.

use ed25519_dalek::Signer;
use mongodb::Database;
use mongodb::bson::{Document, doc};
use reqwest::Method;
use serde_json::{Value, json};
use tokio::task::JoinSet;

use super::go_compare_test::{Answer, FORM, LOGIN, Run, Version, Versions, form, request};
use crate::gocompat::base64::Encoding;
use crate::gocompat::{Bytes, Slice, Time};
use crate::oidc::oidc::{CodeChallenge, GrantType, new_sha_code_challenge};
use crate::oidc::op::{ACCESS_TOKEN_TYPE_BEARER, ACCESS_TOKEN_TYPE_JWT, APPLICATION_TYPE_WEB};
use crate::schema::{self, Client, OIDC_KEY_C, OIDCKey};
use crate::testutil::{block_on, redis_connection};
use crate::types::{NanoTS, WEB_CLIENT_ID};

const AUTH: &str = "/api/oidc/auth";
const CALLBACK: &str = "/api/oidc/auth/callback";
const TOKEN: &str = "/api/oidc/token";
const USER: &str = "/api/oidc/user";
const REVOKE: &str = "/api/oidc/revoke";
const END_SESSION: &str = "/api/oidc/end_session";

const REDIRECT_URI: &str = "https://rp.test/cb";
const VERIFIER: &str = "test-only-code-verifier-0123456789-abcdefghijk";
const ALL_SCOPES: &str = "openid profile email offline_access other";

fn client_key() -> ed25519_dalek::SigningKey {
    ed25519_dalek::SigningKey::from_bytes(&[9; 32])
}

/// The clients, their keys and the users that the steps need.
pub async fn seed(database: &Database) {
    let new = |id: &str| {
        let redirect_uris = vec![REDIRECT_URI.to_string()].into();
        let mut client = Client::new(id.to_string(), "app".into(), redirect_uris, String::new());
        client.update_nano_ts = NanoTS(1);
        client.the_post_logout_redirect_uris = vec!["https://rp.test/bye".to_string()].into();
        client
    };
    let credentials: Slice<GrantType> = vec!["client_credentials".into()].into();
    let clients = [
        new("app"),
        new("other"),
        Client {
            the_access_token_type: ACCESS_TOKEN_TYPE_BEARER,
            the_application_type: APPLICATION_TYPE_WEB,
            ..new("opaque")
        },
        Client {
            the_grant_types: vec!["authorization_code".into()].into(),
            ..new("no_refresh")
        },
        Client {
            the_access_token_type: ACCESS_TOKEN_TYPE_JWT,
            the_grant_types: credentials,
            ..new("credentials")
        },
        Client {
            the_redirect_uris: Slice::default(),
            the_post_logout_redirect_uris: Slice::default(),
            ..new("bare")
        },
        // What `Init` creates.
        Client::new(
            WEB_CLIENT_ID.to_string(),
            "web".into(),
            Slice::default(),
            String::new(),
        ),
    ];
    for client in &clients {
        schema::update_client(client).await.unwrap();
    }

    let keys = [
        (
            "key 1",
            Some(Bytes::from(&client_key().verifying_key().to_bytes())),
        ),
        ("no key", None),
    ];
    for (key_id, key) in keys {
        let key = OIDCKey {
            client_id: "app".to_string(),
            key_id: key_id.to_string(),
            key,
        };
        let query = crate::bson_m! { schema::OIDC_KEY_KEY_ID_B => key.key_id };
        OIDC_KEY_C.get().create_only(&query, &key).await.unwrap();
    }

    let users = database.collection::<Document>("user");
    let user = |id: &str, name: &str| {
        doc! { "user_id": id, "username": name, "username_ns": 1i64 }
    };
    let mut named = user("SYSOP", "sysop.name");
    named.extend(doc! { "familyname": "林", "givenname": "小<明>", "locale": {} });
    let mut broken = user("broken", "broken.name");
    broken.insert("locale", "zh-TW");
    let users_ = [
        named,
        broken,
        user("plain", "plain.name"),
        user("nomail", "nomail.name"),
    ];
    users.insert_many(users_).await.unwrap();
    for user_id in ["SYSOP", "broken", "plain"] {
        let email = format!("{user_id}@rp.test");
        schema::create_user_email(&user_id.into(), &email, true, NanoTS(1))
            .await
            .unwrap();
    }
}

/// The part of the query of a `Location` with this name.
fn param(location: &str, name: &str) -> String {
    let (_, params) = location.split_once(['?', '#']).unwrap();
    let (params, _) = crate::gocompat::binding::parse_query(params.as_bytes());
    let value = params.get(name).and_then(|values| values.first());
    value
        .unwrap_or_else(|| panic!("{name}: {location}"))
        .clone()
}

struct Login<'a> {
    client_id: &'a str,
    username: &'a str,
    scope: &'a str,
    pkce: bool,
    /// More parameters of the request.
    params: &'a [(&'a str, &'a str)],
}

impl Default for Login<'_> {
    fn default() -> Self {
        Login {
            client_id: "app",
            username: "sysop.name",
            scope: ALL_SCOPES,
            pkce: true,
            params: &[],
        }
    }
}

/// Asks for a login. Returns the ID of the auth request.
async fn authorize(run: &mut Run<'_>, login: &Login<'_>) -> String {
    let mut params = vec![
        ("client_id", login.client_id),
        ("redirect_uri", REDIRECT_URI),
        ("scope", login.scope),
        ("state", "state <&> 1"),
    ];
    params.extend(login.params);
    // A challenge can be used only once.
    let verifier = format!("test-only-code-verifier-{:020}", run.record.len());
    let challenge = new_sha_code_challenge(&verifier);
    run.verifier = String::new();
    if login.pkce {
        run.verifier = verifier;
        params.push(("code_challenge", &challenge));
        params.push(("code_challenge_method", "S256"));
    }
    if !login
        .params
        .iter()
        .any(|(name, _)| *name == "response_type")
    {
        params.push(("response_type", "code"));
    }
    let answer = run
        .get("authorize", &format!("{AUTH}?{}", form(&params)))
        .await;
    assert_eq!(answer.status, 302, "{}", answer.body);
    param(&answer.location, "authRequestID")
}

/// The target of the callback after the login page.
async fn log_in(run: &mut Run<'_>, id: &str, username: &str) -> String {
    let answer = run.call(LOGIN, &[id, username]).await;
    let secret = answer["result"].as_str().unwrap();
    let url = run.call("AUTH_CALLBACK_URL", &[id, secret]).await;
    let url = url["result"].as_str().unwrap();
    url.strip_prefix("http://op.test").unwrap().to_string()
}

async fn code(run: &mut Run<'_>, login: &Login<'_>) -> String {
    let id = authorize(run, login).await;
    let callback = log_in(run, &id, login.username).await;
    let answer = run.get("callback", &callback).await;
    param(&answer.location, "code")
}

async fn exchange(run: &mut Run<'_>, client_id: &str, code: &str) -> Answer {
    let verifier = run.verifier.clone();
    let mut params = vec![
        ("grant_type", "authorization_code"),
        ("client_id", client_id),
        ("redirect_uri", REDIRECT_URI),
        ("code", code),
    ];
    if !verifier.is_empty() {
        params.push(("code_verifier", &verifier));
    }
    run.post("exchange", TOKEN, &params).await
}

async fn refresh(run: &mut Run<'_>, client_id: &str, token: &str, scope: &str) -> Answer {
    let mut params = vec![
        ("grant_type", "refresh_token"),
        ("client_id", client_id),
        ("refresh_token", token),
    ];
    if !scope.is_empty() {
        params.push(("scope", scope));
    }
    run.post("refresh", TOKEN, &params).await
}

async fn userinfo(run: &mut Run<'_>, token: &str) -> Answer {
    let authorization = format!("Bearer {token}");
    let headers = [
        ("authorization", authorization.as_str()),
        ("origin", "https://rp.test"),
    ];
    run.send("userinfo", Method::GET, USER, &headers, "").await
}

/// The ID and the subject of an access token.
fn id_and_subject(token: &str) -> [String; 2] {
    let payload = token.split('.').nth(1).unwrap();
    let claims = Encoding::RawUrl.decode(payload.as_bytes()).unwrap();
    let claims: Value = serde_json::from_slice(&claims).unwrap();
    ["jti", "sub"].map(|name| claims[name].as_str().unwrap().to_string())
}

async fn introspect(run: &mut Run<'_>, token: &str, client_id: &str) {
    let [id, subject] = id_and_subject(token);
    run.call("SetIntrospectionFromToken", &[&id, &subject, client_id])
        .await;
}

async fn from_login_to_logout(run: &mut Run<'_>) {
    let login = Login {
        params: &[
            ("nonce", "nonce 1"),
            ("max_age", "60"),
            ("ui_locales", "zh-TW en"),
            ("login_hint", "sysop"),
            ("prompt", "login consent"),
        ],
        ..Login::default()
    };
    let id = authorize(run, &login).await;
    run.call("AuthRequestByID", &[&id]).await;
    let callback = log_in(run, &id, login.username).await;
    run.call("AuthRequestByID", &[&id]).await;
    let answer = run.get("callback", &callback).await;
    assert_eq!(answer.status, 302);
    let code = param(&answer.location, "code");
    let answer = exchange(run, "app", &code).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    let (access, refresh_token) = (answer.field("access_token"), answer.field("refresh_token"));
    exchange(run, "app", &code).await;
    run.get("the callback again", &callback).await;

    let answer = userinfo(run, &access).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    run.call("VerifyAccessToken", &[&access]).await;
    introspect(run, &access, "app").await;
    introspect(run, &access, "other").await;

    let answer = refresh(run, "app", &refresh_token, "").await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    let (new_access, new_refresh) = (answer.field("access_token"), answer.field("refresh_token"));
    refresh(run, "app", &refresh_token, "").await;
    assert_ne!(userinfo(run, &access).await.status, 200);
    assert_eq!(userinfo(run, &new_access).await.status, 200);

    refresh(run, "other", &new_refresh, "").await;
    refresh(run, "app", &new_refresh, "openid unknown").await;
    let answer = refresh(run, "app", &new_refresh, "openid email").await;
    let (access, refresh_token) = (answer.field("access_token"), answer.field("refresh_token"));
    userinfo(run, &access).await;

    // The provider tries to decrypt a token that is not a JWT, and what comes out of a random ID
    // is sometimes taken for an access token. These IDs show both.
    let key = format!("oprefresh:{refresh_token}");
    let stored = run.redis_text(&key).await;
    let fixed = [
        "00000001-0000-4000-8000-000000000000",
        "00000013-0000-4000-8000-000000000000",
    ];
    for id in fixed {
        let stored = stored.replace(&refresh_token, id);
        run.redis(&["SET", &format!("oprefresh:{id}"), &stored])
            .await;
    }
    for (name, client_id, token) in [
        (
            "an access token of another client",
            "other",
            access.as_str(),
        ),
        ("an access token", "app", &access),
        ("a refresh token of another client", "other", fixed[0]),
        ("a refresh token", "app", fixed[0]),
        (
            "a refresh token that looks like something else",
            "app",
            fixed[1],
        ),
        ("nothing", "app", "nothing"),
    ] {
        let params = [("token", token), ("client_id", client_id)];
        run.post(&format!("revoke {name}"), REVOKE, &params).await;
    }
    userinfo(run, &access).await;
    refresh(run, "app", &refresh_token, "").await;

    let logout = [
        ("client_id", "app"),
        ("post_logout_redirect_uri", "https://rp.test/bye"),
        ("state", "x"),
    ];
    run.get("end session", &format!("{END_SESSION}?{}", form(&logout)))
        .await;
    run.get("end session without a client", END_SESSION).await;
}

async fn other_kinds_of_logins(run: &mut Run<'_>) {
    // A client with opaque tokens.
    let login = Login {
        client_id: "opaque",
        ..Login::default()
    };
    let code_ = code(run, &login).await;
    let answer = exchange(run, "opaque", &code_).await;
    let access = answer.field("access_token");
    assert_eq!(access.split('.').count(), 5, "{access}");
    assert_eq!(userinfo(run, &access).await.status, 200);
    let refreshed = refresh(run, "opaque", &answer.field("refresh_token"), "").await;
    userinfo(run, &refreshed.field("access_token")).await;
    let params = [("token", access.as_str()), ("client_id", "opaque")];
    run.post("revoke", REVOKE, &params).await;

    // Without a refresh token.
    let login = Login {
        client_id: "no_refresh",
        ..Login::default()
    };
    let code_ = code(run, &login).await;
    exchange(run, "no_refresh", &code_).await;
    let login = Login {
        scope: "openid",
        ..Login::default()
    };
    let code_ = code(run, &login).await;
    exchange(run, "app", &code_).await;

    // The implicit flow and the response modes.
    for params in [
        &[("response_type", "id_token token"), ("nonce", "n")][..],
        &[("response_type", "id_token"), ("nonce", "n")],
        &[("response_mode", "form_post")],
        &[("response_mode", "fragment")],
        &[("response_mode", "query")],
    ] {
        let login = Login {
            params,
            ..Login::default()
        };
        let id = authorize(run, &login).await;
        let callback = log_in(run, &id, login.username).await;
        run.get("callback", &callback).await;
    }

    // Users without a profile, with one that cannot be read, without an address and unknown ones.
    for username in ["plain.name", "broken.name", "nomail.name", "nobody"] {
        for scope in [ALL_SCOPES, "openid email"] {
            let login = Login {
                username,
                scope,
                ..Login::default()
            };
            let code_ = code(run, &login).await;
            let access = exchange(run, "app", &code_).await.field("access_token");
            userinfo(run, &access).await;
            introspect(run, &access, "app").await;
        }
    }

    // What the login of the API issues.
    let answer = run
        .call("GenAccessAndRefreshTokens", &["sysop.name", "app", ""])
        .await;
    let field = |name: &str| answer["result"][name].as_str().unwrap().to_string();
    userinfo(run, &field("access_token")).await;
    let answer = run
        .call(
            "GenAccessAndRefreshTokens",
            &["sysop.name", "app", &field("refresh_token")],
        )
        .await;
    let access = answer["result"]["access_token"].as_str().unwrap();
    run.call("VerifyAccessToken", &[access]).await;
    run.call(
        "GenAccessAndRefreshTokens",
        &["sysop.name", "app", "nothing"],
    )
    .await;
    run.call("GenAccessAndRefreshTokens", &["sysop.name", "unknown", ""])
        .await;
}

async fn the_callback_and_its_secret(run: &mut Run<'_>) {
    let login = Login::default();
    let id = authorize(run, &login).await;
    for query in ["", "?id=unknown&s=x", "?s=x", "?id=%zz", "?id=a;b"] {
        run.get(query, &format!("{CALLBACK}{query}")).await;
    }
    run.get("before the login", &format!("{CALLBACK}?id={id}"))
        .await;
    let callback = log_in(run, &id, "sysop.name").await;
    run.call(LOGIN, &[&id, "attacker"]).await;
    let secret = param(&callback, "s");
    run.get("without the secret", &format!("{CALLBACK}?id={id}"))
        .await;
    run.get("another secret", &format!("{CALLBACK}?id={id}&s={secret}x"))
        .await;
    run.get(
        "another path",
        &format!("/api/oidc/auth%2Fcallback?id={id}"),
    )
    .await;
    run.get(
        "another path",
        &format!("/api/oidc/%61uth/callback?id={id}"),
    )
    .await;
    run.get("another path", &format!("/api/oidc/auth/callback/?id={id}"))
        .await;
    run.get("another case", &format!("/api/oidc/auth/Callback?id={id}"))
        .await;

    // The body comes before the query.
    let other = authorize(run, &login).await;
    let target = format!("{CALLBACK}?id={id}&s={secret}");
    run.post("another ID in the body", &target, &[("id", &other)])
        .await;
    let headers = [("content-type", "application/x-www-form-urlencoded; charset")];
    run.send("a broken media type", Method::POST, &target, &headers, "")
        .await;
    let headers = [("content-type", FORM)];
    run.send("a broken form", Method::POST, &target, &headers, "a=%")
        .await;
    // Only the ID and the secret of an urlencoded body count.
    let multipart = [("id", &id), ("s", &secret)].map(|(name, value)| {
        format!("--x\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n")
    });
    let multipart = format!("{}--x--\r\n", multipart.concat());
    let form_data = [("content-type", "multipart/form-data; boundary=x")];
    let answer = run
        .send("multipart", Method::POST, CALLBACK, &form_data, &multipart)
        .await;
    assert_eq!(answer.status, 403);
    let large = format!("a={}", "a".repeat(10 << 20));
    run.send("a large form", Method::POST, &target, &headers, &large)
        .await;
    run.post("in the body", CALLBACK, &[("id", &id), ("s", &secret)])
        .await;
    run.post(
        "in the body again",
        CALLBACK,
        &[("id", &id), ("s", &secret)],
    )
    .await;

    // Another path uses up the secret, too.
    let callback = log_in(run, &other, "sysop.name").await;
    let escaped = callback.replace("auth/callback", "auth%2Fcallback");
    run.get("an escaped path", &escaped).await;
    run.get("the right path", &callback).await;

    // The request is gone, but the login is there.
    let gone = authorize(run, &login).await;
    let callback = log_in(run, &gone, "sysop.name").await;
    run.redis(&["DEL", &format!("opreq:{gone}")]).await;
    run.get("the request is gone", &callback).await;
}

async fn requests_that_are_refused(run: &mut Run<'_>) {
    let with = |params: &[(&str, &str)]| {
        let mut all = vec![
            ("client_id", "app"),
            ("redirect_uri", REDIRECT_URI),
            ("response_type", "code"),
            ("scope", "openid"),
        ];
        for (name, value) in params {
            all.retain(|(other, _)| other != name);
            all.push((name, value));
        }
        format!("{AUTH}?{}", form(&all))
    };
    let challenge = new_sha_code_challenge(VERIFIER);
    let once = [
        ("code_challenge", challenge.as_str()),
        ("code_challenge_method", "S256"),
    ];
    for params in [
        &[("client_id", "unknown")][..],
        &[("client_id", "")],
        &[("client_id", "bare")],
        &[("redirect_uri", "https://rp.test/other")],
        &[("scope", "profile")],
        &[("response_type", "token")],
        &[("prompt", "none")],
        &[("prompt", "none login")],
        &[("prompt", "unknown")],
        // A challenge can only be used once.
        &once,
        &once,
    ] {
        run.get("authorize", &with(params)).await;
    }

    let code_ = code(run, &Login::default()).await;
    exchange(run, "other", &code_).await;
    exchange(run, "app", &code_).await;
    let code_ = code(run, &Login::default()).await;
    let verifier = run.verifier.clone();
    let params = [
        ("grant_type", "authorization_code"),
        ("client_id", "app"),
        ("redirect_uri", "https://rp.test/other"),
        ("code", &code_),
        ("code_verifier", &verifier),
    ];
    run.post("another redirect URI", TOKEN, &params).await;
    exchange(run, "app", "unknown").await;
    exchange(run, "unknown", "unknown").await;

    let code_ = code(run, &Login::default()).await;
    run.verifier.push('x');
    exchange(run, "app", &code_).await;
    let without = Login {
        pkce: false,
        ..Login::default()
    };
    let code_ = code(run, &without).await;
    exchange(run, "app", &code_).await;
    let without = Login {
        client_id: "opaque",
        ..without
    };
    let code_ = code(run, &without).await;
    exchange(run, "opaque", &code_).await;

    refresh(run, "app", "unknown", "").await;
    refresh(run, "unknown", "unknown", "").await;
    for (client_id, secret) in [
        ("credentials", "x"),
        ("credentials", ""),
        ("app", "x"),
        ("no", "x"),
    ] {
        let params = [
            ("grant_type", "client_credentials"),
            ("client_id", client_id),
            ("client_secret", secret),
            ("scope", "openid other"),
        ];
        run.post("client credentials", TOKEN, &params).await;
        let basic = Encoding::Std.encode(format!("{client_id}:{secret}").as_bytes());
        let basic = format!("Basic {basic}");
        let headers = [("content-type", FORM), ("authorization", basic.as_str())];
        let body = "grant_type=client_credentials";
        run.send("client credentials", Method::POST, TOKEN, &headers, body)
            .await;
    }
    for token in ["", "unknown", "a.b.c"] {
        userinfo(run, token).await;
    }
    for target in [
        "/.well-known/openid-configuration",
        "/api/oidc/keys",
        "/api/oidc/unknown",
    ] {
        run.get(target, target).await;
    }
}

/// `private_key_jwt`, whose keys are in the database.
async fn assertions_of_clients(run: &mut Run<'_>) {
    let sign = |algorithm: &str, key_id: &str, key: &ed25519_dalek::SigningKey, issuer: &str| {
        let now = Time::now().unix();
        let header = json!({ "alg": algorithm, "kid": key_id });
        let claims = json!({
            "iss": issuer, "sub": issuer, "aud": "http://op.test", "iat": now, "exp": now + 60,
        });
        let [header, claims] =
            [header, claims].map(|part| Encoding::RawUrl.encode(part.to_string().as_bytes()));
        let signature = key.sign(format!("{header}.{claims}").as_bytes()).to_bytes();
        format!("{header}.{claims}.{}", Encoding::RawUrl.encode(&signature))
    };
    let another_key = ed25519_dalek::SigningKey::from_bytes(&[8; 32]);
    for (algorithm, key_id, key, issuer) in [
        ("EdDSA", "key 1", client_key(), "app"),
        ("EdDSA", "key 1", another_key, "app"),
        // Only this one is accepted, and the key is looked up.
        ("RS256", "key 1", client_key(), "app"),
        ("RS256", "key 1", client_key(), "other"),
        ("RS256", "no key", client_key(), "app"),
        ("RS256", "unknown", client_key(), "app"),
    ] {
        let assertion = sign(algorithm, key_id, &key, issuer);
        let name = format!("{algorithm} {key_id} {issuer}");
        let grant = "urn:ietf:params:oauth:grant-type:jwt-bearer";
        let params = [
            ("grant_type", grant),
            ("assertion", &assertion),
            ("scope", "openid a"),
        ];
        run.post(&name, TOKEN, &params).await;
        let kind = "urn:ietf:params:oauth:client-assertion-type:jwt-bearer";
        let params = [
            ("grant_type", "refresh_token"),
            ("refresh_token", "unknown"),
            ("client_assertion_type", kind),
            ("client_assertion", &assertion),
        ];
        run.post(&name, TOKEN, &params).await;
        let params = [
            ("token", "unknown"),
            ("client_assertion_type", kind),
            ("client_assertion", &assertion),
        ];
        run.post(&name, REVOKE, &params).await;
    }
}

#[test]
fn flows_are_like_go() {
    let versions = Versions::start();
    versions.compare(from_login_to_logout);
    versions.compare(other_kinds_of_logins);
    versions.compare(the_callback_and_its_secret);
    versions.compare(requests_that_are_refused);
    versions.compare(assertions_of_clients);
}

/// Sends the same request many times at once, half of them to each version.
async fn send_at_once(versions: &Versions, target: &str, body: &str) -> Vec<u16> {
    let mut requests = JoinSet::new();
    for i in 0..16 {
        let version = [Version::Go, Version::Rust][i % 2];
        let address = versions.address(version).to_string();
        let (target, body) = (target.to_string(), body.to_string());
        requests.spawn(async move {
            let headers = [("content-type", FORM)];
            let (answer, _) = request(&address, Method::POST, &target, &headers, &body).await;
            answer.status
        });
    }
    requests.join_all().await
}

fn assert_one_success(statuses: &[u16], success: u16) {
    let successes = statuses.iter().filter(|status| **status == success);
    assert_eq!(successes.count(), 1, "{statuses:?}");
}

/// Two servers can run on the same databases, and both versions while one replaces the other.
#[test]
fn what_can_be_used_once_is_used_once_by_both_versions() {
    let versions = Versions::start();
    block_on(async {
        let database = crate::testutil::mongo_database().await;
        seed(&database).await;
        for _ in 0..10 {
            let mut auth_request = schema::OIDCAuthRequest::new_by_username("sysop.name", "app");
            auth_request.redirect_uri = REDIRECT_URI.to_string();
            auth_request.id = uuid::Uuid::new_v4().to_string();
            auth_request.subject = String::new();
            auth_request.code_challenge = Some(CodeChallenge {
                challenge: new_sha_code_challenge(VERIFIER),
                method: "S256".into(),
            });
            schema::save_auth_request(&auth_request).await.unwrap();
            let secret = schema::set_auth_request_is_auth(&auth_request.id, "sysop.name").await;
            let secret = secret.unwrap();
            let body = form(&[("id", &auth_request.id), ("s", &secret)]);
            assert_one_success(&send_at_once(&versions, CALLBACK, &body).await, 302);

            let mut redis = redis_connection().await;
            let keys: Vec<String> = redis::cmd("KEYS")
                .arg("opchal:*")
                .query_async(&mut redis)
                .await
                .unwrap();
            let [key] = keys.try_into().unwrap();
            let body = form(&[
                ("grant_type", "authorization_code"),
                ("client_id", "app"),
                ("redirect_uri", REDIRECT_URI),
                ("code", key.strip_prefix("opchal:").unwrap()),
                ("code_verifier", VERIFIER),
            ]);
            assert_one_success(&send_at_once(&versions, TOKEN, &body).await, 200);

            let keys: Vec<String> = redis::cmd("KEYS")
                .arg("oprefresh:*")
                .query_async(&mut redis)
                .await
                .unwrap();
            let [key] = keys.try_into().unwrap();
            let token = key.strip_prefix("oprefresh:").unwrap();
            let body = form(&[
                ("grant_type", "refresh_token"),
                ("client_id", "app"),
                ("refresh_token", token),
            ]);
            assert_one_success(&send_at_once(&versions, TOKEN, &body).await, 200);
            let () = redis::cmd("FLUSHDB").query_async(&mut redis).await.unwrap();
        }
    });
}
