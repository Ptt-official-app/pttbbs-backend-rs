//! Sends the requests of `tools/api/boards_test.go` to the handlers of boards and favorites, and
//! compares the answers and the requests to go-pttbbs with those that `tools/export-fixtures api`
//! has recorded.

use std::sync::{Arc, Mutex};

use axum::http::Method;
use axum::routing::{MethodRouter, get, post};
use serde::Deserialize;
use serde_json::{Value, json};

use super::load_popular_boards_test::HotBoards;
use super::ptt_web_test::use_brdname_lists;
use super::testinit::{TestRequest, enable_all_guest_mode, log_in, use_provider};
use super::*;
use crate::boardd;
use crate::gocompat::json as go_json;
use crate::pttbbs::bbs;
use crate::pttbbs::ptttype::{PERM, PERM_BOARD, PERM_LOGINOK, PERM_SYSOP, RestrictReason};
use crate::schema::{
    self, UserDetail, new_board_summary_from_ptt_web, update_board_summaries, update_user_detail,
};
use crate::testutil::block_on;
use crate::testutil::fixture::json as fixture;
use crate::testutil::http_server::{Answer, HttpServer, ReceivedRequest};
use crate::types::{
    GO_PTTBBS_PREFIX, IS_OVER_18_NAME, IS_OVER_18_VALUE, NanoTS, PRODUCTION, SERVICE_MODE,
};
use crate::{db, types};

const UPDATE_NANO_TS: NanoTS = NanoTS(1234567890000000000);

#[derive(Deserialize)]
struct Scenario {
    name: String,
    all_guest: bool,
    white_list: Option<serde_json::Map<String, Value>>,
    black_list: Option<serde_json::Map<String, Value>>,
    boards: Option<Vec<Value>>,
    hidden: Option<Vec<i64>>,
    web_boards: Option<Vec<WebBoard>>,
    hot_boards: Option<Vec<HotBoard>>,
    steps: Vec<Step>,
}

#[derive(Deserialize)]
struct WebBoard {
    name: String,
    n_user: isize,
    is_popular: bool,
    is_over18: bool,
}

#[derive(Deserialize)]
struct HotBoard {
    bid: u32,
    name: String,
    num_posts: u32,
}

#[derive(Deserialize)]
struct Step {
    wrapper: String,
    target: String,
    body: String,
    user: String,
    over18: bool,
    answers: Vec<StepAnswer>,

    status: u16,
    response_body: String,
    requests: Vec<String>,
}

#[derive(Clone, Deserialize)]
struct StepAnswer {
    status: u16,
    body: String,
}

fn route(wrapper: &str) -> (&'static str, MethodRouter) {
    match wrapper {
        "GetBoardDetail" => (GET_BOARD_DETAIL_R, get(get_board_detail_wrapper)),
        "GetBoardDetailAllGuest" => (GET_BOARD_DETAIL_R, get(get_board_detail_all_guest_wrapper)),
        "GetBoardSummary" => (GET_BOARD_SUMMARY_R, get(get_board_summary_wrapper)),
        "GetBoardSummaryAllGuest" => (
            GET_BOARD_SUMMARY_R,
            get(get_board_summary_all_guest_wrapper),
        ),
        "LoadPopularBoards" => (LOAD_POPULAR_BOARDS_R, get(load_popular_boards_wrapper)),
        "LoadPopularBoardsAllGuest" => (
            LOAD_POPULAR_BOARDS_R,
            get(load_popular_boards_all_guest_wrapper),
        ),
        "LoadGeneralBoards" => (LOAD_GENERAL_BOARDS_R, get(load_general_boards_wrapper)),
        "LoadGeneralBoardsByClass" => (
            LOAD_GENERAL_BOARDS_BY_CLASS_R,
            get(load_general_boards_by_class_wrapper),
        ),
        "LoadAutoCompleteBoards" => (
            LOAD_AUTO_COMPLETE_BOARDS_R,
            get(load_auto_complete_boards_wrapper),
        ),
        "LoadClassBoards" => (LOAD_CLASS_BOARDS_R, get(load_class_boards_wrapper)),
        "CreateBoard" => (CREATE_BOARD_R, post(create_board_wrapper)),
        "LoadFavoriteBoards" => (LOAD_FAVORITE_BOARDS_R, get(load_favorite_boards_wrapper)),
        "AddFavoriteBoard" => (ADD_FAVORITE_BOARD_R, post(add_favorite_board_wrapper)),
        "AddFavoriteFolder" => (ADD_FAVORITE_FOLDER_R, post(add_favorite_folder_wrapper)),
        "AddFavoriteLine" => (ADD_FAVORITE_LINE_R, post(add_favorite_line_wrapper)),
        "DeleteFavorite" => (DELETE_FAVORITE_R, post(delete_favorite_wrapper)),
        _ => panic!("{wrapper}"),
    }
}

/// `rustPTTBBS`: go-pttbbs with the answers of a step.
#[derive(Default)]
struct Upstream {
    boards: Vec<Value>,
    hidden: Vec<i64>,
    answers: Vec<StepAnswer>,
    written: String,
}

impl Upstream {
    fn answer(&mut self, request: &ReceivedRequest) -> Answer {
        let params: Value = serde_json::from_str(&request.body).unwrap_or_default();
        if request.target.ends_with("/favorites/post") {
            self.written = params["content"].as_str().unwrap_or_default().to_string();
        }
        if self.answers.is_empty() {
            return Answer::new(599, "");
        }
        let answer = self.answers.remove(0);
        let body = answer
            .body
            .replace("{boards}", &self.boards_by_bids(&params));
        Answer::new(answer.status, &body.replace("{written}", &self.written))
    }

    fn boards_by_bids(&self, params: &Value) -> String {
        let bids = params["bids"].as_array().into_iter().flatten();
        let boards = bids.filter_map(|bid| self.boards.iter().find(|each| each["pttbid"] == *bid));
        let boards = boards.map(|board| {
            let mut board = board.clone();
            if self.hidden.contains(&board["pttbid"].as_i64().unwrap()) {
                board["reason"] = json!(1);
            }
            board.to_string()
        });
        boards.collect::<Vec<_>>().join(",")
    }
}

/// `rustSeedBoards`
async fn seed(scenario: &Scenario) {
    let user = |user_id: &str, over18, userlevel: PERM| UserDetail {
        user_id: user_id.into(),
        username: user_id.to_string(),
        over18,
        userlevel,
        ..Default::default()
    };
    for user in [
        user("SYSOP", true, PERM_SYSOP | PERM_LOGINOK),
        user("creator", true, PERM_BOARD | PERM_LOGINOK),
        user("reader", true, PERM_LOGINOK),
        user("child", false, PERM_LOGINOK),
        user("guest", true, PERM(0)),
    ] {
        update_user_detail(&user).await.unwrap();
    }

    let boards = scenario.boards.iter().flatten().map(|board| {
        let mut summary = bbs::BoardSummary::default();
        go_json::from_slice(board.to_string().as_bytes(), &mut summary).unwrap();
        assert_eq!(summary.reason, RestrictReason::default());
        Some(summary)
    });
    let boards: Vec<_> = boards.collect();
    let stored = deserialize_boards_and_update_db(&boards, UPDATE_NANO_TS);
    stored.await.unwrap();
    for each in scenario.web_boards.iter().flatten() {
        let title = format!("標題{}", each.name);
        let board = new_board_summary_from_ptt_web(
            &each.name,
            &title,
            "◎",
            "嘰哩",
            each.n_user,
            0,
            NanoTS(0),
            each.is_over18,
            UPDATE_NANO_TS,
            UPDATE_NANO_TS,
        );
        let mut board = board.unwrap();
        board.is_popular = each.is_popular;
        update_board_summaries(&[board], UPDATE_NANO_TS)
            .await
            .unwrap();
    }
}

fn to_boards(hot_boards: &[HotBoard]) -> Vec<boardd::Board> {
    let to_board = |each: &HotBoard| boardd::Board {
        bid: each.bid,
        name: each.name.clone(),
        num_posts: each.num_posts,
        ..Default::default()
    };
    hot_boards.iter().map(to_board).collect()
}

fn set_lists(scenario: &Scenario) {
    let white_list = scenario.white_list.iter().flatten();
    let white_list = white_list.map(|(name, id)| (&**name, id.as_i64().unwrap() as isize));
    let black_list = scenario.black_list.iter().flatten();
    let black_list =
        black_list.map(|(name, is_invalid)| (name.clone(), *is_invalid == json!(true)));
    use_brdname_lists(&white_list.collect::<Vec<_>>(), &[]);
    BRDNAME_BLACK_LIST_MAP.set(Some(Arc::new(black_list.collect())));
}

/// `rustServeBoard`. The status is 0 when the handler panics.
async fn serve(step: &Step) -> (u16, String, String) {
    let (route, handler) = route(&step.wrapper);
    let method = if step.wrapper.starts_with("Add")
        || ["CreateBoard", "DeleteFavorite"].contains(&&*step.wrapper)
    {
        Method::POST
    } else {
        Method::GET
    };
    let mut request = TestRequest::new(method, &step.target).body(step.body.clone());
    if step.over18 {
        let cookie = format!("{}={}", IS_OVER_18_NAME.get(), IS_OVER_18_VALUE.get());
        request = request.header("Cookie", &cookie);
    }
    let mut token = String::new();
    if !step.user.is_empty() {
        token = log_in(&step.user).await;
        request = request.user(&token);
    }
    match tokio::spawn(request.send(route, handler)).await {
        Ok(response) => (response.status.as_u16(), response.body, token),
        Err(e) => {
            assert!(e.is_panic(), "{e}");
            (0, String::new(), token)
        }
    }
}

fn received(request: &ReceivedRequest, token: &str) -> String {
    let mut authorization = request.header("authorization").to_string();
    if !token.is_empty() {
        authorization = authorization.replace(token, "{token}");
    }
    [
        &*request.method,
        &request.target,
        &request.body,
        &authorization,
        request.header("x-forwarded-for"),
    ]
    .join(" ")
}

fn differences_of(scenario: &Scenario) -> Vec<String> {
    let _types = types::testinit::set_is_test();
    let _db = db::testinit::set_is_test();
    let _schema = schema::testinit::set_is_test();
    let _boardd = match &scenario.hot_boards {
        Some(hot_boards) => boardd::replace_cli(Arc::new(HotBoards(Ok(to_boards(hot_boards))))),
        None => boardd::testinit::set_is_test(),
    };
    SERVICE_MODE.set(PRODUCTION.into());
    let _provider = use_provider();
    let _all_guest = scenario.all_guest.then(enable_all_guest_mode);
    set_lists(scenario);

    let upstream = Arc::new(Mutex::new(Upstream {
        boards: scenario.boards.clone().unwrap_or_default(),
        hidden: scenario.hidden.clone().unwrap_or_default(),
        ..Default::default()
    }));
    let answering = upstream.clone();
    let server = HttpServer::start(move |request| answering.lock().unwrap().answer(request));
    let prefix = GO_PTTBBS_PREFIX.replace(format!("{}/v1", server.url));

    let differences = block_on(async {
        seed(scenario).await;
        let mut differences = Vec::new();
        for (idx, step) in scenario.steps.iter().enumerate() {
            upstream.lock().unwrap().answers = step.answers.clone();
            let (status, body, token) = serve(step).await;
            let requests = server.received();
            let requests = requests.iter().map(|each| received(each, &token));
            let got = (status, body, requests.collect::<Vec<_>>());
            let want = (
                step.status,
                step.response_body.clone(),
                step.requests.clone(),
            );
            if got != want {
                differences.push(format!(
                    "{} {idx} {} {} {} {}\n  got  {got:?}\n  want {want:?}",
                    scenario.name, step.wrapper, step.target, step.user, step.body
                ));
            }
        }
        differences
    });
    GO_PTTBBS_PREFIX.set(prefix);
    BRDNAME_WHITE_LIST_MAP.reset();
    BRDNAME_BLACK_LIST_MAP.reset();
    differences
}

#[test]
fn the_handlers_of_boards_answer_like_go() {
    let scenarios: Vec<Scenario> = fixture("api/boards.json");
    let number_of_steps: usize = scenarios.iter().map(|each| each.steps.len()).sum();
    assert!(number_of_steps > 300, "{number_of_steps}");
    let differences: Vec<String> = scenarios.iter().flat_map(differences_of).collect();
    let number = differences.len();
    let shown = differences.iter().take(10).cloned().collect::<Vec<_>>();
    assert!(
        differences.is_empty(),
        "{number} differ:\n{}",
        shown.join("\n")
    );
}
