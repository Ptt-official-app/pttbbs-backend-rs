//! Compares the functions of this package and the values of `mock` with the results of the Go version,
//! from `tools/export-fixtures apitypes`. It can also write as many random cases as needed to another
//! file, which is read instead when its path is in `APITYPES_CASES`.

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};

use super::*;
use crate::go_struct;
use crate::gocompat::bson::{RawValue, elements};
use crate::gocompat::{Error, GoString, GoValue, error, json};
use crate::mock::{ARTICLE_LIST_RESULT, BOARD_LIST_RESULT, COMMENT_LIST_RESULT};
use crate::pttbbs::bbs::UUserID;
use crate::pttbbs::types::IS_ALL_GUEST;
use crate::schema;
use crate::types::{ContentID, IS_CARRIAGE_RETURN, SERVICE_MODE};

const CASES_ENV: &str = "APITYPES_CASES";
const FIXTURE: &str = "tests/fixtures/apitypes/cases.bson";

/// The type and the BSON of a value.
type Encoded = (u8, Vec<u8>);

go_struct! {
    #[derive(Debug)]
    struct Settings {
        is_all_guest: bool => IsAllGuest bson:"is_all_guest";
        service_mode: String => ServiceMode bson:"service_mode";
        is_carriage_return: bool => IsCarriageReturn bson:"is_carriage_return";
    }
}

impl Settings {
    fn use_them(self) {
        IS_ALL_GUEST.set(self.is_all_guest);
        SERVICE_MODE.set(self.service_mode.as_str().into());
        IS_CARRIAGE_RETURN.set(self.is_carriage_return);
    }
}

fn field<'a>(document: &'a [u8], name: &str) -> RawValue<'a> {
    let mut fields = elements(document).unwrap().map(Result::unwrap);
    let (_, value) = fields.find(|(key, _)| key == name).unwrap();
    value
}

fn decode<T: GoValue + Default>(value: RawValue<'_>) -> T {
    let mut decoded = T::default();
    decoded.bson_decode(value).unwrap();
    decoded
}

struct Args<'a>(RawValue<'a>);

impl Args<'_> {
    fn get<T: GoValue + Default>(&self, idx: usize) -> T {
        decode(field(self.0.data, &idx.to_string()))
    }

    fn user_board_info(&self, idx: usize) -> UserBoardInfo {
        UserBoardInfo {
            read: self.get(idx),
            fav: self.get(idx + 1),
            stat: self.get(idx + 2),
        }
    }
}

fn encode(value: &dyn GoValue) -> Encoded {
    let mut data = Vec::new();
    (value.bson_encode(&mut data).unwrap(), data)
}

macro_rules! results {
    ($($value:expr),+ $(,)?) => {
        vec![$(encode(&$value)),+]
    };
}

fn to_json(value: &dyn GoValue) -> String {
    String::from_utf8(json::to_vec(value).unwrap()).unwrap()
}

fn error_text(error: Option<Error>) -> String {
    error.map(|e| e.to_string()).unwrap_or_default()
}

/// Go returns empty values together with an error.
fn or_empty<T: Default>(result: error::Result<T>) -> (T, String) {
    match result {
        Ok(value) => (value, String::new()),
        Err(error) => (T::default(), error_text(Some(error))),
    }
}

fn from_json<T: GoValue + Default>(text: String) -> Vec<Encoded> {
    let mut params = T::default();
    let error = json::from_slice(text.as_bytes(), &mut params).err();
    let error = error.map(|e| e.to_string()).unwrap_or_default();
    results![to_json(&params), error]
}

fn call(function: &str, args: &Args<'_>) -> Vec<Encoded> {
    match function {
        "NewArticleCommentFromArticle" => {
            results![to_json(&ArticleComment::from_article(&args.get(0)))]
        }
        "NewArticleCommentFromComment" => {
            let comment = ArticleComment::from_comment(&args.get(0), &args.get(1));
            results![to_json(&comment)]
        }
        "NewArticleSummary" => {
            results![to_json(&ArticleSummary::new(&args.get(0), &args.get(1)))]
        }
        "NewArticleSummaryFromWithRegex" => {
            let summary = ArticleSummary::from_with_regex(&args.get(0), &args.get(1));
            results![to_json(&summary)]
        }
        "NewBoardDetail" => {
            let idx: String = args.get(1);
            results![to_json(&BoardDetail::new(&args.get(0), &idx, &args.get(2)))]
        }
        "NewBoardSummary" => {
            let (idx, user_id): (String, UUserID) = (args.get(1), args.get(2));
            let info = args.user_board_info(3);
            results![to_json(&BoardSummary::new(
                &args.get(0),
                &idx,
                &info,
                &user_id
            ))]
        }
        "NewBoardSummaryFromUserFavorites" => {
            let board: Option<schema::BoardSummary> = args.get(2);
            let info = args.user_board_info(3);
            let board = board.as_ref().map(|board| (board, &info));
            let summary = BoardSummary::from_user_favorites(&args.get(0), &args.get(1), board);
            results![to_json(&summary)]
        }
        "NewComment" => results![to_json(&Comment::new(&args.get(0), &args.get(1)))],
        "NewManArticleSummary" => {
            results![to_json(&ManArticleSummary::new(&args.get(0), &args.get(1)))]
        }
        "FArticleID.ToArticleID" => {
            let id: FArticleID = args.get(0);
            results![id.to_article_id(), id.to_man_article_id()]
        }
        "SerializeArticleCommentIdx" => {
            let (the_type, idx): (String, String) = (args.get(0), args.get(1));
            results![serialize_article_comment_idx(&the_type, &idx)]
        }
        "DeserializeArticleCommentIdx" => {
            let result = deserialize_article_comment_idx(&args.get::<String>(0));
            let ((the_type, idx), error) = or_empty(result);
            results![the_type, idx, error]
        }
        "SerializeContentIdx" => {
            let content_id: ContentID = args.get(0);
            results![serialize_content_idx(&content_id, args.get(1))]
        }
        "DeserializeContentIdx" => {
            let result = deserialize_content_idx(&args.get::<String>(0));
            let ((content_id, idx), error) = or_empty(result);
            results![content_id, idx, error]
        }
        "SerializeCommentIdx" => results![serialize_comment_idx(args.get(0), &args.get(1))],
        "DeserializeCommentIdx" => {
            let (nano_ts, comment_id) = deserialize_comment_idx(&args.get::<String>(0));
            results![nano_ts, comment_id]
        }
        "DeleteCommentParams.ToComment" => {
            let params = DeleteCommentParams {
                reason: args.get(0),
                ..Default::default()
            };
            let comment = params.to_comment(args.get(1), &args.get(2), "127.0.0.1", args.get(3));
            results![comment]
        }
        "ReplyCommentParams.ToComment" => {
            let params = ReplyCommentParams {
                comment_id: args.get(0),
                content: args.get(1),
            };
            let remote_addr: String = args.get(3);
            results![params.to_comment(
                &args.get(2),
                &remote_addr,
                &args.get(4),
                &args.get(5),
                args.get(6),
                args.get(7),
            )]
        }
        "DeleteCommentParams from JSON" => from_json::<DeleteCommentParams>(args.get(0)),
        "ReplyCommentParams from JSON" => from_json::<ReplyCommentParams>(args.get(0)),
        "BOARD_DETAIL_FIELD_MAP" => {
            let map = BTreeMap::from(BOARD_DETAIL_FIELD_MAP);
            results![serde_json::to_string(&map).unwrap()]
        }
        "mock.ArticleListResult" => results![to_json(&*ARTICLE_LIST_RESULT)],
        "mock.BoardListResult" => results![to_json(&*BOARD_LIST_RESULT)],
        "mock.CommentListResult" => results![to_json(&*COMMENT_LIST_RESULT)],
        _ => panic!("unknown function: {function}"),
    }
}

fn show(results: &Option<Vec<Encoded>>) -> String {
    let Some(results) = results else {
        return "panic".to_string();
    };
    let results = results.iter().map(|(_, data)| data.escape_ascii());
    results.map(|each| format!("\n    {each}")).collect()
}

#[test]
fn the_functions_return_what_go_returns() {
    let _state = crate::types::testinit::set_is_test();
    let path = std::env::var(CASES_ENV).unwrap_or_else(|_| FIXTURE.to_string());
    let cases = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));

    let mut n_cases = BTreeMap::<String, usize>::new();
    let mut failures = Vec::new();
    let mut rest = cases.as_slice();
    while let Some(length) = rest.first_chunk::<4>() {
        let (case, others) = rest.split_at(u32::from_le_bytes(*length) as usize);
        rest = others;

        decode::<Settings>(field(case, "settings")).use_them();
        let function: String = decode(field(case, "function"));
        let args = Args(field(case, "args"));
        let expected = field(case, "results");
        // Go panics too when there are no results.
        let expected: Option<Vec<Encoded>> = (!expected.is_null()).then(|| {
            let results = elements(expected.data).unwrap().map(Result::unwrap);
            let results = results.map(|(_, value)| (value.element_type, value.data.to_vec()));
            results.collect()
        });
        let got = catch_unwind(AssertUnwindSafe(|| call(&function, &args))).ok();
        if got != expected {
            failures.push(format!(
                "{function}:\n  args: {}\n  got: {}\n  expected: {}",
                args.0.data.escape_ascii(),
                show(&got),
                show(&expected),
            ));
        }
        if expected.is_some() {
            *n_cases.entry(function).or_default() += 1;
        }
    }
    IS_ALL_GUEST.reset();
    IS_CARRIAGE_RETURN.reset();

    println!("compared: {n_cases:?}");
    let shown: Vec<&str> = failures.iter().take(5).map(String::as_str).collect();
    assert!(
        failures.is_empty(),
        "{} differ:\n{}",
        failures.len(),
        shown.join("\n")
    );
    assert_eq!(n_cases.len(), 24, "{n_cases:?}");
}

#[test]
fn an_owner_that_is_not_utf8_is_replaced_in_json() {
    let comment = Comment {
        owner: GoString::from(&b"\xa4a"[..]),
        ..Default::default()
    };
    assert!(to_json(&comment).contains(r#""owner":"\ufffda""#));
}
