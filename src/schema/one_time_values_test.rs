//! Values that may be used or created once, when many requests use them at the same time.

use tokio::task::JoinSet;

use super::testinit::setup_test;
use super::*;
use crate::db;
use crate::gocompat::Duration;
use crate::gocompat::error::{Error, Result};
use crate::pttbbs::bbs::UUserID;
use crate::testutil::block_on;
use crate::types::NanoTS;

const ROUNDS: usize = 20;
const CALLERS: usize = 32;

/// The results of the calls that succeeded, after checking the error of the others.
async fn winners<Fut, T>(call: impl Fn() -> Fut, error: Error) -> Vec<T>
where
    Fut: Future<Output = Result<T>> + Send + 'static,
    T: Send + 'static,
{
    let mut calls = JoinSet::new();
    for _ in 0..CALLERS {
        calls.spawn(call());
    }
    let mut won = Vec::new();
    for result in calls.join_all().await {
        match result {
            Ok(value) => won.push(value),
            Err(e) => assert_eq!(e, error),
        }
    }
    won
}

#[test]
fn a_code_is_exchanged_once() {
    let _state = setup_test();
    block_on(async {
        for _ in 0..ROUNDS {
            save_oidc_code("request", "code").await.unwrap();
            let won = winners(|| consume_oidc_code("code"), ERR_NOT_FOUND).await;
            assert_eq!(won, ["request"]);
        }
    });
}

#[test]
fn a_refresh_token_is_rotated_once() {
    let _state = setup_test();
    let token = OIDCRefreshToken {
        id: "token".to_string(),
        ..Default::default()
    };
    block_on(async {
        for _ in 0..ROUNDS {
            set_oidc_refresh_token(&token).await.unwrap();
            let won = winners(|| consume_oidc_refresh_token("token"), ERR_NOT_FOUND).await;
            assert_eq!(won, std::slice::from_ref(&token));
        }
    });
}

#[test]
fn a_callback_secret_is_accepted_once() {
    let _state = setup_test();
    block_on(async {
        for i in 0..ROUNDS {
            let id = format!("request {i}");
            let secret = set_auth_request_is_auth(&id, "user").await.unwrap();
            let call = || {
                let (id, secret) = (id.clone(), secret.clone());
                async move { consume_auth_request_callback_secret(&id, &secret).await }
            };
            let answers = winners(call, ERR_NOT_FOUND).await;
            assert_eq!(answers.len(), CALLERS);
            assert_eq!(answers.iter().filter(|is_valid| **is_valid).count(), 1);
        }
    });
}

#[test]
fn a_callback_secret_belongs_to_its_request() {
    let _state = setup_test();
    block_on(async {
        let secret = set_auth_request_is_auth("a", "user").await.unwrap();
        for (id, secret) in [("b", secret.as_str()), ("a", "other"), ("a", ""), ("", "")] {
            let is_valid = consume_auth_request_callback_secret(id, secret).await;
            assert_eq!(is_valid, Ok(false), "{id:?} {secret:?}");
        }
        let is_valid = consume_auth_request_callback_secret("a", &secret).await;
        assert_eq!(is_valid, Ok(true));
    });
}

#[test]
fn an_auth_request_is_bound_to_one_user() {
    let _state = setup_test();
    block_on(async {
        for i in 0..ROUNDS {
            let id = format!("request {i}");
            let call = || {
                let id = id.clone();
                async move { set_auth_request_is_auth(&id, "user").await }
            };
            let won = winners(call, db::ERR_RDB_ALREADY_EXISTS).await;
            assert_eq!(won.len(), 1);
        }
    });
}

#[test]
fn a_lock_has_one_holder() {
    let _state = setup_test();
    block_on(async {
        for _ in 0..ROUNDS {
            let call = || try_lock("lock", Duration::from_secs(10));
            let won = winners(call, db::ERR_RDB_ALREADY_EXISTS).await;
            assert_eq!(won.len(), 1);
            unlock("lock", &won[0]).await.unwrap();
        }
    });
}

#[test]
fn every_attempt_gets_a_number_of_its_own() {
    let _state = setup_test();
    block_on(async {
        let expire = Duration::from_secs(10);
        let call = move || async move { incr_2fa_attempt(&"SYSOP".into(), expire).await };
        let mut attempts = winners(call, ERR_NOT_FOUND).await;
        attempts.sort();
        assert_eq!(attempts, (1..=CALLERS as i64).collect::<Vec<_>>());
    });
}

#[test]
fn an_email_token_is_not_overwritten() {
    let _state = setup_test();
    block_on(async {
        let expire = Duration::from_secs(10);
        let call = move || set_email_verification("a@example.com", expire);
        let mut tokens = winners(call, ERR_NOT_FOUND).await;
        tokens.sort();
        tokens.dedup();
        assert_eq!(tokens.len(), CALLERS);
    });
}

#[test]
fn an_email_address_has_one_owner() {
    let _state = setup_test();
    block_on(async {
        for round in 0..ROUNDS {
            let email = format!("{round}@example.com");
            let mut calls = JoinSet::new();
            for caller in 0..CALLERS {
                let (user_id, email) = (UUserID(format!("{round}-{caller}")), email.clone());
                calls.spawn(async move {
                    create_user_email(&user_id, &email, true, NanoTS(1))
                        .await
                        .map(|()| user_id)
                });
            }
            let results = calls.join_all().await;
            let owners: Vec<UUserID> = results.into_iter().filter_map(Result::ok).collect();
            let stored = get_user_email_by_email(&email).await.unwrap().unwrap();
            assert_eq!(owners, [stored.user_id]);
        }
    });
}

#[test]
fn an_id_email_address_has_one_owner() {
    let _state = setup_test();
    block_on(async {
        for round in 0..ROUNDS {
            let email = format!("{round}@example.com");
            let mut calls = JoinSet::new();
            for caller in 0..CALLERS {
                let (user_id, email) = (UUserID(format!("{round}-{caller}")), email.clone());
                calls.spawn(async move {
                    create_user_id_email(&user_id, &email, NanoTS(1))
                        .await
                        .map(|()| user_id)
                });
            }
            let results = calls.join_all().await;
            let owners: Vec<UUserID> = results.into_iter().filter_map(Result::ok).collect();
            let stored = get_user_id_email_by_email(&email, NanoTS(1)).await.unwrap();
            assert_eq!(owners, [stored.unwrap().user_id]);
        }
    });
}

#[test]
fn the_newest_of_many_updates_stays() {
    let _state = setup_test();
    block_on(async {
        for round in 0..ROUNDS {
            let user_id = UUserID(round.to_string());
            let user = |update_nano_ts| UserDetail {
                user_id: user_id.clone(),
                username: round.to_string(),
                update_nano_ts: NanoTS(update_nano_ts),
                ..Default::default()
            };
            update_user_detail(&user(0)).await.unwrap();
            let mut calls = JoinSet::new();
            for update_nano_ts in 1..=CALLERS as i64 {
                let user = user(update_nano_ts);
                calls.spawn(async move { update_user_detail(&user).await });
            }
            calls.join_all().await;
            let stored = get_user_detail_by_user_id(&user_id).await.unwrap();
            assert_eq!(stored.update_nano_ts, NanoTS(CALLERS as i64));
        }
    });
}
