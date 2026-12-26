//! Compares searches that need several rounds with those of the Go version, which come from
//! `tools/schema/article_search_test.go`.

use mongodb::bson::Bson;

use super::go_article_commands_test::{take_executed, text};
use super::testinit::setup_test;
use super::*;
use crate::db::command_log::Recording;
use crate::go_struct;
use crate::gocompat::Slice;
use crate::pttbbs::bbs::{ArticleID, BBoardID};
use crate::testutil::{block_on, fixture};
use crate::types::NanoTS;

const FILE: &str = "schema/article_searches.bson";

go_struct! {
    #[derive(Debug)]
    struct SearchCase {
        name: String => Name bson: "name";
        bboard_id: BBoardID => BBoardID bson: "bid";
        keywords: Slice<String> => Keywords bson: "keywords";
        create_nano_ts: NanoTS => CreateNanoTS bson: "create_nano_ts";
        article_id: ArticleID => ArticleID bson: "aid";
        descending: bool => Descending bson: "descending";
        limit: isize => Limit bson: "limit";
        article_ids: Slice<ArticleID> => ArticleIDs bson: "article_ids";
        next_idx: String => NextIdx bson: "next_idx";
        executed: Slice<Bson> => Executed bson: "executed";
    }
}

#[test]
fn searches_need_the_rounds_of_go() {
    let _state = setup_test();
    let articles: Slice<ArticleSummaryWithRegex> = fixture::bson_var(FILE, "articles");
    let cases: Slice<SearchCase> = fixture::bson_var(FILE, "searches");
    assert!(!cases.is_empty());
    block_on(async {
        update_article_summary_with_regexes(&articles, NanoTS(1))
            .await
            .unwrap();
        let recording = Recording::start();
        for case in &cases[..] {
            let (found, next_idx) = get_article_summaries_by_regex(
                &case.bboard_id,
                &case.keywords,
                case.create_nano_ts,
                &case.article_id,
                case.descending,
                case.limit,
            )
            .await
            .unwrap();
            let executed: Vec<String> = take_executed(&recording).iter().map(text).collect();

            // A nil list stays nil, so that it is not equal to an empty one.
            let mut article_ids = Slice::nil();
            if !found.is_nil() {
                article_ids = found.iter().map(|each| each.article_id.clone()).collect();
            }
            assert_eq!(article_ids, case.article_ids, "{}", case.name);
            assert_eq!(next_idx, case.next_idx, "{}", case.name);
            let expected: Vec<String> = case
                .executed
                .iter()
                .map(|entry| text(entry.as_document().unwrap()))
                .collect();
            assert_eq!(executed, expected, "{}", case.name);
        }
    });
}
