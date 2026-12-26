//! Compares how the params of the handlers that write are read from a query, a form and JSON with
//! what `tools/export-fixtures api` has recorded.

use serde::Deserialize;

use super::*;
use crate::apitypes::{DeleteCommentParams, ReplyCommentParams};
use crate::gocompat::GoValue;
use crate::gocompat::binding::{bind_form, bind_json, bind_query};
use crate::gocompat::json::to_vec;
use crate::testutil::fixture;

#[derive(Deserialize)]
struct Case {
    params: String,
    kind: String,
    text: String,
    bound: String,
    error: String,
}

fn bind<T: GoValue + Default>(case: &Case) -> (String, String) {
    let mut params = T::default();
    let result = match &*case.kind {
        "query" => bind_query(&case.text, &mut params),
        "form" => bind_form("", case.text.as_bytes(), &mut params),
        _ => bind_json(case.text.as_bytes(), &mut params),
    };
    let bound = String::from_utf8(to_vec(&params).unwrap()).unwrap();
    (bound, result.err().map_or(String::new(), |e| e.to_string()))
}

#[test]
fn the_params_of_writes_are_read_as_in_go() {
    let cases: Vec<Case> = fixture::json("api/writes_bindings.json");
    assert!(cases.len() > 800, "{}", cases.len());
    let mut differences = Vec::new();
    for case in &cases {
        let got = match &*case.params {
            "CreateArticleParams" => bind::<CreateArticleParams>(case),
            "EditArticleParams" => bind::<EditArticleParams>(case),
            "CrossPostParams" => bind::<CrossPostParams>(case),
            "DeleteArticlesParams" => bind::<DeleteArticlesParams>(case),
            "CreateCommentParams" => bind::<CreateCommentParams>(case),
            "ReplyCommentsParams" => bind::<ReplyCommentsParams>(case),
            "DeleteCommentsParams" => bind::<DeleteCommentsParams>(case),
            "CreateRankParams" => bind::<CreateRankParams>(case),
            "ReplyCommentParams" => bind::<ReplyCommentParams>(case),
            "DeleteCommentParams" => bind::<DeleteCommentParams>(case),
            name => panic!("{name}"),
        };
        if (&got.0, &got.1) != (&case.bound, &case.error) {
            differences.push(format!(
                "{} {} {}\n  got  {got:?}\n  want {:?}",
                case.params,
                case.kind,
                case.text,
                (&case.bound, &case.error)
            ));
        }
    }
    let number = differences.len();
    let shown = differences.iter().take(10).cloned().collect::<Vec<_>>();
    assert!(number == 0, "{number} differ:\n{}", shown.join("\n"));
}
