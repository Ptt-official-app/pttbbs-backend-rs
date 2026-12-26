use super::http_post::parse_result;
use super::testinit::set_is_test;
use super::*;
use crate::go_test;
use crate::gocompat::error::Result;
use crate::pttbbs::api::{
    CheckExistsUserParams, CheckExistsUserResult, GetArticleParams, GetArticleResult, LOGIN_R,
    LoginParams, LoginResult, RegisterResult,
};
use crate::testutil::serial;

#[test]
fn test_parse_result() {
    let t = go_test!("Test_parseResult");
    let _serial = serial();
    let _state = set_is_test();

    t.run("", || {
        let expected = LoginResult {
            jwt: "test_token".into(),
            token_type: "bearer".into(),
            ..Default::default()
        };
        let mut result: Option<LoginResult> = None;
        let answer = parse_result(Some(expected.clone()), &mut result);
        assert_eq!(answer, (200, Ok(())));
        assert_eq!(result, Some(expected));
    });
    t.run("", || {
        let expected = RegisterResult {
            jwt: "test_token".into(),
            token_type: "bearer".into(),
            ..Default::default()
        };
        let mut result: Option<RegisterResult> = None;
        parse_result(Some(expected.clone()), &mut result).1.unwrap();
        assert_eq!(result, Some(expected));
    });
}

#[test]
fn an_unknown_url_is_an_error() {
    let mut result: Option<LoginResult> = None;
    let got = http_post("/unknown", &LoginParams::default(), &mut result);
    assert_eq!(got, (500, Err(ERR_URL)));
    assert_eq!(result, None);
}

#[test]
fn a_login_returns_a_token_of_the_user() {
    let _serial = serial();
    let params = LoginParams {
        username: "SYSOP".into(),
        ..Default::default()
    };
    let mut result: Option<LoginResult> = None;
    let (status_code, error): (isize, Result<()>) = http_post(LOGIN_R, &params, &mut result);
    assert_eq!((status_code, error), (200, Ok(())));
    let result = result.unwrap();
    assert_eq!(result.user_id, "SYSOP");
    assert_eq!(result.jwt.split('.').count(), 3);
}

#[test]
fn an_unknown_user_leaves_the_result_empty() {
    let params = CheckExistsUserParams {
        username: "unknown".into(),
    };
    let mut result: Option<CheckExistsUserResult> = None;
    let (status_code, _) = http_post("/existsuser", &params, &mut result);
    assert_eq!(status_code, 200);
    assert_eq!(result, None);
}

#[test]
fn the_second_article_detail_is_newer() {
    let _serial = serial();
    GET_ARTICLE_DETAIL_COUNT.set(0);
    let mtimes: Vec<i32> = (0..3)
        .map(|_| {
            let mut result: Option<GetArticleResult> = None;
            let url = "/board/10_WhoAmI/article/1VtWRel9";
            http_post(url, &GetArticleParams::default(), &mut result)
                .1
                .unwrap();
            result.unwrap().mtime.0
        })
        .collect();
    assert_eq!(mtimes, [1_608_386_280, 1_608_386_300, 1_608_386_280]);
}
