//! Calls to the storage of the OpenID provider, compared with the Go version.

use serde_json::{Value, json};

use super::go_compare_test::{LOGIN, Run, Versions};
use crate::gocompat::{Duration, Time};

fn result(answer: &Value, name: &str) -> String {
    let value = answer["result"][name].as_str();
    value
        .unwrap_or_else(|| panic!("{name}: {answer}"))
        .to_string()
}

async fn auth_requests(run: &mut Run<'_>) {
    let requests = [
        json!({}),
        json!({ "client_id": "app", "prompt": "none" }),
        json!({ "client_id": "app", "prompt": "none none" }),
        json!({ "client_id": "app", "prompt": "login unknown", "max_age": 0 }),
        json!({
            "client_id": "app", "scope": "openid <&>", "redirect_uri": "https://rp.test/cb?a=b",
            "response_type": "code", "response_mode": "fragment", "state": "狀態\u{2028}",
            "nonce": "n", "ui_locales": "zh-TW en", "login_hint": "SYSOP", "max_age": 3600,
            "code_challenge": "challenge 1", "code_challenge_method": "S256",
        }),
        // The challenge is there already.
        json!({ "client_id": "app", "code_challenge": "challenge 1" }),
    ];
    for request in requests {
        for username in ["", "sysop.name"] {
            let created = run
                .call("CreateAuthRequest", &[&request.to_string(), username])
                .await;
            if created["error"].is_string() {
                continue;
            }
            let id = result(&created, "id");
            run.call("AuthRequestByID", &[&id]).await;
            run.call("SaveAuthCode", &[&id, "code"]).await;
            run.call("SaveAuthCode", &[&id, "code"]).await;
            run.call(LOGIN, &[&id, "sysop.name"]).await;
            run.call(LOGIN, &[&id, "attacker"]).await;
            run.call("AuthRequestByCode", &["code"]).await;
            run.call("AuthRequestByCode", &["code"]).await;
            run.call("DeleteAuthRequest", &[&id]).await;
            run.call("DeleteAuthRequest", &[&id]).await;
            run.call("AuthRequestByID", &[&id]).await;
        }
    }
    // The code outlives the request.
    run.call("SaveAuthCode", &["unknown", "code"]).await;
    run.call("AuthRequestByCode", &["code"]).await;
}

async fn tokens(run: &mut Run<'_>) {
    let auth_request = json!({ "client_id": "app", "scope": "openid", "redirect_uri": "x" });
    let auth_request = run
        .call("CreateAuthRequest", &[&auth_request.to_string(), ""])
        .await;
    let id = result(&auth_request, "id");
    // Before and after the login.
    for _ in 0..2 {
        run.call("CreateAccessToken", &["id", &id]).await;
        run.call("CreateAccessAndRefreshTokens", &["id", &id, ""])
            .await;
        run.call(LOGIN, &[&id, "sysop.name"]).await;
    }
    run.call("CreateAccessToken", &["username", "sysop.name"])
        .await;
    run.call("CreateAccessToken", &["client", "credentials"])
        .await;
    run.call(
        "CreateAccessAndRefreshTokens",
        &["client", "credentials", ""],
    )
    .await;

    let issued = run
        .call(
            "CreateAccessAndRefreshTokens",
            &["username", "sysop.name", ""],
        )
        .await;
    let (access, refresh) = (result(&issued, "id"), result(&issued, "refresh_token"));
    run.call("TokenRequestByRefreshToken", &[&refresh]).await;
    run.call("TokenRequestByRefreshToken", &["unknown"]).await;
    run.call("GetRefreshTokenInfo", &["app", &refresh]).await;
    run.call("GetRefreshTokenInfo", &["other", &refresh]).await;
    run.call("GetRefreshTokenInfo", &["app", "unknown"]).await;
    for client in ["app", "other"] {
        run.call(
            "SetIntrospectionFromToken",
            &[&access, "sysop.name", client],
        )
        .await;
        run.call("SetIntrospectionFromToken", &[&access, "nobody", client])
            .await;
    }
    let key = format!("opaccess:{access}");
    let stored = run.redis_text(&key).await;
    let mut shared: Value = serde_json::from_str(&stored).unwrap();
    shared["aud"] = json!(["first", "app", "last"]);
    run.redis(&["SET", &key, &shared.to_string()]).await;
    for client in ["first", "app", "last", "other"] {
        run.call(
            "SetIntrospectionFromToken",
            &[&access, "sysop.name", client],
        )
        .await;
    }
    run.redis(&["SET", &key, &stored]).await;
    // The subject and the origin are not looked at.
    run.call(
        "SetUserinfoFromToken",
        &[&access, "nobody", "https://evil.test"],
    )
    .await;
    run.call("SetUserinfoFromToken", &["unknown", "sysop.name", ""])
        .await;
    run.call(
        "SetIntrospectionFromToken",
        &["unknown", "sysop.name", "app"],
    )
    .await;

    // With the token as its own request, as the provider does.
    run.call("CreateAccessToken", &["refresh", &refresh]).await;
    let renewed = run
        .call(
            "CreateAccessAndRefreshTokens",
            &["refresh", &refresh, &refresh],
        )
        .await;
    let (new_access, new_refresh) = (result(&renewed, "id"), result(&renewed, "refresh_token"));
    run.call(
        "CreateAccessAndRefreshTokens",
        &["username", "sysop.name", &refresh],
    )
    .await;

    for (token, client) in [
        (&new_access, "other"),
        (&new_access, "app"),
        (&new_access, "app"),
        (&new_refresh, "other"),
        (&new_refresh, "app"),
        (&new_refresh, "app"),
    ] {
        run.call("RevokeToken", &[token, "sysop.name", client])
            .await;
    }
}

/// Tokens that Redis still holds, although they have expired.
async fn expired_tokens(run: &mut Run<'_>) {
    for expired in [
        "2020-01-01T00:00:00Z",
        "2020-01-01T08:00:00.5+08:00",
        "0001-01-01T00:00:00Z",
    ] {
        let issued = run
            .call(
                "CreateAccessAndRefreshTokens",
                &["username", "sysop.name", ""],
            )
            .await;
        let (access, refresh) = (result(&issued, "id"), result(&issued, "refresh_token"));
        for key in [format!("opaccess:{access}"), format!("oprefresh:{refresh}")] {
            let mut token: Value = serde_json::from_str(&run.redis_text(&key).await).unwrap();
            token["exp"] = expired.into();
            run.redis(&["SET", &key, &token.to_string()]).await;
        }
        run.call("SetUserinfoFromToken", &[&access, "", ""]).await;
        run.call("SetIntrospectionFromToken", &[&access, "sysop.name", "app"])
            .await;
        run.call("GetRefreshTokenInfo", &["app", &refresh]).await;
        // It is used up all the same.
        run.call(
            "CreateAccessAndRefreshTokens",
            &["refresh", &refresh, &refresh],
        )
        .await;
        run.call("TokenRequestByRefreshToken", &[&refresh]).await;
        run.call("SetUserinfoFromToken", &[&access, "", ""]).await;
    }
}

/// The lifetime of the new token starts again.
async fn renewal_of_an_old_token(run: &mut Run<'_>) {
    let issued = run
        .call(
            "CreateAccessAndRefreshTokens",
            &["username", "sysop.name", ""],
        )
        .await;
    let refresh = result(&issued, "refresh_token");
    let key = format!("oprefresh:{refresh}");
    let mut token: Value = serde_json::from_str(&run.redis_text(&key).await).unwrap();
    let soon = Time::now() + Duration::from_secs(500);
    token["exp"] = soon.format_rfc3339_nano().into();
    run.redis(&["SET", &key, &token.to_string()]).await;
    run.call(
        "CreateAccessAndRefreshTokens",
        &["refresh", &refresh, &refresh],
    )
    .await;
}

async fn sessions(run: &mut Run<'_>) {
    run.call("TerminateSession", &["sysop.name", "app"]).await;
    let issued = run
        .call(
            "CreateAccessAndRefreshTokens",
            &["username", "sysop.name", ""],
        )
        .await;
    run.call("TerminateSession", &["sysop.name", "other"]).await;
    run.call("TerminateSession", &["", "app"]).await;
    run.call("TerminateSession", &["sysop.name", "app"]).await;
    run.call("SetUserinfoFromToken", &[&result(&issued, "id"), "", ""])
        .await;

    // One token of the set has expired, and one has no refresh token.
    let issued = run
        .call("CreateAccessToken", &["username", "sysop.name"])
        .await;
    run.redis(&["DEL", &format!("opaccess:{}", result(&issued, "id"))])
        .await;
    run.call("TerminateSession", &["sysop.name", "app"]).await;
    run.call("CreateAccessToken", &["username", "sysop.name"])
        .await;
    run.call("TerminateSession", &["sysop.name", "app"]).await;
}

async fn clients_and_keys(run: &mut Run<'_>) {
    for client in ["app", "opaque", "bare", "credentials", "web", "unknown", ""] {
        for function in ["GetClientByClientID", "ClientCredentialsTokenRequest"] {
            run.call(function, &[client]).await;
        }
        for function in ["ClientCredentials", "AuthorizeClientIDSecret"] {
            run.call(function, &[client, "secret"]).await;
        }
    }
    for (key, client) in [
        ("key 1", "app"),
        ("no key", "app"),
        ("key 1", "other"),
        ("", ""),
    ] {
        run.call("GetKeyByIDAndClientID", &[key, client]).await;
    }
}

/// What is in Redis is not what the versions have stored.
async fn broken_values(run: &mut Run<'_>) {
    for broken in [
        "null",
        "",
        "{",
        "[]",
        r#"{"exp":1}"#,
        r#"{"id":5,"appid":"app"}"#,
    ] {
        for prefix in ["opaccess:", "oprefresh:", "opreq:", "opchal:"] {
            run.redis(&["SET", &format!("{prefix}broken"), broken])
                .await;
        }
        run.call("SetUserinfoFromToken", &["broken", "", ""]).await;
        run.call(
            "SetIntrospectionFromToken",
            &["broken", "sysop.name", "app"],
        )
        .await;
        run.call("GetRefreshTokenInfo", &["app", "broken"]).await;
        run.call("TokenRequestByRefreshToken", &["broken"]).await;
        run.call("AuthRequestByID", &["broken"]).await;
        run.call("DeleteAuthRequest", &["broken"]).await;
        run.call(
            "CreateAccessAndRefreshTokens",
            &["username", "sysop.name", "broken"],
        )
        .await;
        run.call("RevokeToken", &["broken", "", "app"]).await;
        run.redis(&["DEL", "opaccess:broken"]).await;
        run.call("RevokeToken", &["broken", "", "app"]).await;
        run.call("AuthRequestByCode", &["broken"]).await;

        // The request is fine, but not the login.
        run.redis(&["SET", "opreq:broken", r#"{"id":"broken"}"#])
            .await;
        run.redis(&["SET", "opreqauth:broken", broken]).await;
        run.call("AuthRequestByID", &["broken"]).await;
    }

    // Every token of a session is deleted, and the last error is returned.
    for (id, broken) in [
        ("first", "{"),
        ("second", "[]"),
        ("third", r#"{"id":"third"}"#),
    ] {
        run.redis(&["SADD", "opaccesssubcli:sysop.name:app", id])
            .await;
        let token = json!({ "id": format!("{id}-other"), "refresh": id });
        run.redis(&["SET", &format!("opaccess:{id}"), &token.to_string()])
            .await;
        run.redis(&["SET", &format!("opaccess:{id}-other"), broken])
            .await;
    }
    run.call("TerminateSession", &["sysop.name", "app"]).await;
    run.redis(&["FLUSHDB"]).await;

    // Redis refuses commands that do not fit to the type of a value.
    for (step, key) in [
        ("sadd", "opaccesssubcli:sysop.name:app"),
        ("smembers", "opaccesssubcli:sysop.name:app"),
    ] {
        run.redis(&["SET", key, "text"]).await;
        if step == "sadd" {
            run.call("CreateAccessToken", &["username", "sysop.name"])
                .await;
            run.call(
                "CreateAccessAndRefreshTokens",
                &["username", "sysop.name", ""],
            )
            .await;
        } else {
            run.call("TerminateSession", &["sysop.name", "app"]).await;
        }
        run.redis(&["DEL", key]).await;
    }
    let issued = run
        .call(
            "CreateAccessAndRefreshTokens",
            &["username", "sysop.name", ""],
        )
        .await;
    let (access, refresh) = (result(&issued, "id"), result(&issued, "refresh_token"));
    let set = "opaccesssubcli:sysop.name:app";
    run.redis(&["DEL", set]).await;
    run.redis(&["SET", set, "text"]).await;
    // The token is deleted, but not its ID in the set.
    run.call(
        "CreateAccessAndRefreshTokens",
        &["refresh", &refresh, &refresh],
    )
    .await;
    run.call("RevokeToken", &[&access, "", "app"]).await;
    for key in [format!("opaccess:{access}"), format!("oprefresh:{refresh}")] {
        run.redis(&["DEL", &key]).await;
        run.redis(&["HSET", &key, "a", "b"]).await;
    }
    run.call("SetUserinfoFromToken", &[&access, "", ""]).await;
    run.call("RevokeToken", &[&access, "", "app"]).await;
    run.call("RevokeToken", &[&refresh, "", "app"]).await;
}

#[test]
fn the_storage_is_like_go() {
    let versions = Versions::start();
    versions.compare(auth_requests);
    versions.compare(tokens);
    versions.compare(expired_tokens);
    versions.compare(renewal_of_an_old_token);
    versions.compare(sessions);
    versions.compare(clients_and_keys);
    versions.compare(broken_values);
}
