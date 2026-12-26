//! Compares the articles for go-pttbbs with those that `tools/export-fixtures api` has recorded.

use super::testinit::setup_test;
use super::*;
use crate::gocompat::{Bytes, Slice, json};
use crate::pttbbs::api::EditArticleParams;
use crate::pttbbs::bbs::{ArticleID, BBoardID};
use crate::schema::{COMMENT_C, Comment, update_comments};
use crate::testutil::block_on;
use crate::types::{NanoTS, Rune};
use crate::{bson_m, go_struct};

go_struct! {
    /// `body` is what go-pttbbs gets of the article.
    #[derive(Debug, Clone, PartialEq)]
    pub struct LinesCase {
        pub content: Slice<Slice<Option<Rune>>> => Content json:"content";
        pub signature: Bytes => Signature json:"signature";
        pub comments: Slice<Bytes> => Comments json:"comments";
        pub body: String => Body json:"body";
    }
}

#[test]
fn an_article_has_the_nil_and_the_empty_lines_of_go() {
    let _state = setup_test();
    let recorded = std::fs::read("tests/fixtures/api/lines.json").unwrap();
    let mut cases: Slice<LinesCase> = Slice::default();
    json::from_slice(&recorded, &mut cases).unwrap();
    assert!(cases.len() > 10);
    let (board_id, article_id): (BBoardID, ArticleID) = ("10_board".into(), "article".into());

    block_on(async {
        for case in cases.iter() {
            let everything = bson_m! { "bid" => board_id };
            COMMENT_C.get().remove(&everything).await.unwrap();
            let comments = case.comments.iter().enumerate().map(|(idx, dbcs)| Comment {
                bboard_id: board_id.clone(),
                article_id: article_id.clone(),
                comment_id: format!("comment{idx}").as_str().into(),
                dbcs: dbcs.clone(),
                ..Default::default()
            });
            update_comments(&comments.collect::<Vec<_>>(), NanoTS(1))
                .await
                .unwrap();

            let signature = &case.signature;
            let mut content = case.content.to_vec();
            let compiled = edit_article_compile_content(
                &board_id,
                &article_id,
                &mut content,
                &mut [],
                signature,
            );
            let params = EditArticleParams {
                content: compiled.await.unwrap(),
                ..Default::default()
            };
            let body = String::from_utf8(json::to_vec(&params).unwrap()).unwrap();
            assert_eq!(body, case.body, "{case:?}");
        }
    });
}
