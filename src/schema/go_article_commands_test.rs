//! Compares the commands that MongoDB executes with those of the Go version. The calls are the same
//! as in `tools/schema/commands_test.go`. A call depends on what those before it have stored.

use mongodb::bson::{Bson, Document};

use super::testinit::setup_test;
use super::*;
use crate::db::command_log::Recording;
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::{ArticleID, BBoardID, UUserID};
use crate::testutil::{block_on, fixture};
use crate::types::{CommentID, ContentID, ManArticleID, NanoTS, to_board_article_id};

/// What MongoDB has executed since the last call.
pub(super) fn take_executed(recording: &Recording) -> Vec<Document> {
    let normalized_entry = |mut entry: Document| {
        let command = entry.get_document_mut("command").unwrap();
        *command = normalized(std::mem::take(command));
        entry
    };
    let entries = recording.take().into_iter();
    entries.map(normalized_entry).collect()
}

/// `normalized` of the exporter: removes what differs between two runs or between the drivers, and
/// sorts the keys of what Go builds as a map. The order of the fields to sort by, and of those to
/// write, is kept.
pub(crate) fn normalized(command: Document) -> Document {
    let ignored = ["lsid", "$clusterTime", "$db", "txnNumber", "maxTimeMS"];
    let command = command.into_iter();
    command
        .filter(|(key, _)| !ignored.contains(&key.as_str()))
        .map(|(key, value)| match (key.as_str(), value) {
            ("q" | "query" | "filter" | "projection" | "pipeline", value) => {
                (key, with_sorted_keys(value))
            }
            ("u" | "update", Bson::Document(update)) => (key, normalized_update(update).into()),
            (_, value) => (key, value),
        })
        .collect()
}

fn normalized_update(update: Document) -> Document {
    let mut operators: Vec<(String, Bson)> = update.into_iter().collect();
    operators.sort_by(|(a, _), (b, _)| a.cmp(b));
    let operators = operators.into_iter();
    operators
        .map(|(operator, fields)| match operator.as_str() {
            "$unset" => (operator, with_sorted_keys(fields)),
            _ => (operator, fields),
        })
        .collect()
}

pub(crate) fn with_sorted_keys(value: Bson) -> Bson {
    match value {
        Bson::Document(document) => {
            let mut fields: Vec<(String, Bson)> = document.into_iter().collect();
            fields.sort_by(|(a, _), (b, _)| a.cmp(b));
            let fields = fields.into_iter();
            Bson::Document(fields.map(|(k, v)| (k, with_sorted_keys(v))).collect())
        }
        Bson::Array(items) => items.into_iter().map(with_sorted_keys).collect(),
        value => value,
    }
}

/// The text shows the order of the keys, which does not count when documents are compared. The
/// server does not care about the order of the options of a command.
pub(crate) fn text(entry: &Document) -> String {
    let mut options: Vec<_> = entry.get_document("command").unwrap().iter().collect();
    options.sort_by_key(|(key, _)| key.as_str());
    format!("{:?} {:?} {options:?}", entry.get("op"), entry.get("ns"))
}

struct Calls {
    recording: Recording,
    expected: std::vec::IntoIter<Document>,
}

impl Calls {
    async fn check<T>(&mut self, name: &str, result: Result<T>) {
        let executed: Vec<String> = take_executed(&self.recording).iter().map(text).collect();
        let expected = self.expected.next().unwrap();
        assert_eq!(name, expected.get_str("name").unwrap());
        let error = result.err().map_or(String::new(), |e| e.to_string());
        assert_eq!(error, expected.get_str("error").unwrap(), "{name}");
        let expected = expected.get_array("executed").unwrap().iter();
        let expected: Vec<String> = expected
            .map(|entry| text(entry.as_document().unwrap()))
            .collect();
        assert_eq!(executed, expected, "{name}");
    }
}

fn board() -> BBoardID {
    "1_board".into()
}

fn sysop() -> UUserID {
    "SYSOP".into()
}

fn ids<T: for<'a> From<&'a str>>(ids: &[&str]) -> Slice<T> {
    ids.iter().map(|id| T::from(id)).collect()
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| item.to_string()).collect()
}

fn summaries(update_nano_ts: i64, article_ids: &[&str]) -> Vec<ArticleSummary> {
    let summary = |id: &&str| ArticleSummary {
        bboard_id: board(),
        article_id: (*id).into(),
        board_article_id: to_board_article_id(&board(), &(*id).into()),
        update_nano_ts: NanoTS(update_nano_ts),
        ..Default::default()
    };
    article_ids.iter().map(summary).collect()
}

fn numbered_comments(n: isize) -> Vec<Comment> {
    let comment = |i: isize| Comment {
        bboard_id: board(),
        article_id: "a".into(),
        comment_id: CommentID(i.to_string()),
        update_nano_ts: NanoTS(1),
        ..Default::default()
    };
    (0..n).map(comment).collect()
}

fn numbered_comment_summaries(n: isize) -> Vec<CommentSummary> {
    let summary = |i: isize| CommentSummary {
        comment_id: CommentID(i.to_string()),
        ..Default::default()
    };
    (0..n).map(summary).collect()
}

fn numbered_content_blocks(n: isize, update_nano_ts: i64) -> Vec<ContentBlock> {
    let block = |idx| ContentBlock {
        bboard_id: board(),
        article_id: "a".into(),
        content_id: "c".into(),
        idx,
        update_nano_ts: NanoTS(update_nano_ts),
        ..Default::default()
    };
    (0..n).map(block).collect()
}

fn man_summaries(update_nano_ts: i64, n: isize) -> Vec<ManArticleSummary> {
    let summary = |idx| ManArticleSummary {
        bboard_id: board(),
        article_id: "D1/M.1234567890.A.ABC".into(),
        level_idx: "D1".into(),
        idx,
        update_nano_ts: NanoTS(update_nano_ts),
        ..Default::default()
    };
    (0..n).map(summary).collect()
}

/// `call!(calls, "name", function(arguments))`
macro_rules! call {
    ($calls:ident, $name:expr, $call:expr) => {{
        let result = $call.await;
        $calls.check($name, result).await
    }};
}

#[test]
fn every_function_executes_the_commands_of_go() {
    let _state = setup_test();
    let expected = fixture::documents("schema/article_commands.json");
    block_on(async {
        let mut calls = Calls {
            recording: Recording::start(),
            expected: expected.into_iter(),
        };
        call_article_updates(&mut calls).await;
        call_article_queries(&mut calls).await;
        call_searches(&mut calls).await;
        call_article_deletes(&mut calls).await;
        call_comments(&mut calls).await;
        call_content_blocks(&mut calls).await;
        call_man_articles(&mut calls).await;
        call_ranks(&mut calls).await;
        assert_eq!(calls.expected.next(), None);
    });
}

async fn call_article_updates(calls: &mut Calls) {
    let (b, a) = (&board(), &ArticleID::from("a"));

    let name = "UpdateArticleSummaries: none";
    call!(calls, name, update_article_summaries(&[], NanoTS(1)));
    let name = "UpdateArticleSummaries: new";
    let new = summaries(1, &["a", "b"]);
    call!(calls, name, update_article_summaries(&new, NanoTS(1)));
    let name = "UpdateArticleSummaries: one is new";
    let one_is_new = summaries(2, &["a", "c"]);
    call!(
        calls,
        name,
        update_article_summaries(&one_is_new, NanoTS(2))
    );
    let name = "UpdateArticleSummaryWithRegexes: none";
    call!(
        calls,
        name,
        update_article_summary_with_regexes(&[], NanoTS(1))
    );
    let name = "UpdateArticleSummaryWithRegexes: one is new";
    let one_is_new = [
        ArticleSummaryWithRegex {
            bboard_id: board(),
            article_id: "d".into(),
            board_article_id: "1_board:d".into(),
            title_regex: strings(&["x"]).into(),
            create_time: NanoTS(5),
            idx: "5@d".into(),
            ..Default::default()
        },
        ArticleSummaryWithRegex {
            bboard_id: board(),
            article_id: "a".into(),
            board_article_id: "1_board:a".into(),
            title_regex: strings(&["x"]).into(),
            title: "x".into(),
            create_time: NanoTS(6),
            idx: "6@a".into(),
            update_nano_ts: NanoTS(3),
            ..Default::default()
        },
    ];
    let update = update_article_summary_with_regexes(&one_is_new, NanoTS(3));
    call!(calls, name, update);

    let edit = ArticleEditSummary::new(NanoTS(1), b"ab", b"[c]ab", b"c", NanoTS(4));
    let update = update_article_edit_summary(b, a, &edit, NanoTS(4));
    call!(calls, "UpdateArticleEditSummary", update);
    let edit = ArticleEditSummary::default();
    let update = update_article_edit_summary(b, a, &edit, NanoTS(4));
    call!(calls, "UpdateArticleEditSummary: older", update);

    let info = ArticleContentInfo::default();
    let new = "e".into();
    let update = update_article_content_info(b, &new, &info);
    call!(calls, "UpdateArticleContentInfo: new", update);
    let info = ArticleContentInfo {
        content_id: "c".into(),
        content_update_nano_ts: NanoTS(7),
        ..Default::default()
    };
    let update = update_article_content_info(b, a, &info);
    call!(calls, "UpdateArticleContentInfo", update);
    let info = ArticleContentInfo {
        content_update_nano_ts: NanoTS(7),
        ..Default::default()
    };
    let update = update_article_content_info(b, a, &info);
    call!(calls, "UpdateArticleContentInfo: older", update);
    let name = "GetArticleContentInfo";
    call!(calls, name, get_article_content_info(b, a, false));
    let name = "GetArticleContentInfo: content";
    call!(calls, name, get_article_content_info(b, a, true));
    let name = "UpdateArticleContentMTime";
    call!(calls, name, update_article_content_mtime(b, a, NanoTS(8)));
    let name = "GetArticleContentMTime";
    call!(calls, name, get_article_content_mtime(b, a));

    let first_comments = ArticleFirstComments {
        bboard_id: board(),
        article_id: a.clone(),
        first_comments_update_nano_ts: NanoTS(9),
        ..Default::default()
    };
    let update = update_article_first_comments(&first_comments);
    call!(calls, "UpdateArticleFirstComments", update);
    let comments = ArticleComments {
        bboard_id: board(),
        article_id: a.clone(),
        comments_update_nano_ts: NanoTS(10),
        ..Default::default()
    };
    call!(
        calls,
        "UpdateArticleComments",
        update_article_comments(&comments)
    );
    let update = update_article_comments_by_article_id(b, a, NanoTS(11));
    call!(calls, "UpdateArticleCommentsByArticleID", update);
    let name = "UpdateArticleRank";
    call!(calls, name, update_article_rank(b, a, -3, NanoTS(12)));
    let unknown = "unknown".into();
    let update = update_article_rank(b, &unknown, 1, NanoTS(12));
    call!(calls, "UpdateArticleRank: unknown", update);
}

async fn call_article_queries(calls: &mut Calls) {
    let (b, a) = (&board(), &ArticleID::from("a"));
    let both = &ids(&["a", "b"]);

    let name = "GetArticleDetailSummary";
    call!(calls, name, get_article_detail_summary(b, a));
    let get = get_article_detail_summaries(b, "", false, 0, false);
    call!(calls, "GetArticleDetailSummaries", get);
    let get = get_article_detail_summaries(b, "5@d", false, 2, true);
    call!(calls, "GetArticleDetailSummaries: from", get);
    let get = get_article_detail_summaries(b, "5@d", true, 3, false);
    call!(calls, "GetArticleDetailSummaries: descending", get);
    let get = get_article_n_comments_by_article_ids(b, both);
    call!(calls, "GetArticleNCommentsByArticleIDs", get);
    call!(calls, "GetArticlePermInfo", get_article_perm_info(b, a));
    call!(
        calls,
        "GetArticlesPermInfo",
        get_articles_perm_info(b, both)
    );
    call!(calls, "GetArticleSummary", get_article_summary(b, a));
    let name = "GetArticleSummaryWithRegex";
    call!(calls, name, get_article_summary_with_regex(b, a));
    let board_article_ids = ids(&["1_board:a"]);
    let get = get_article_summaries_by_board_article_ids(&board_article_ids);
    call!(calls, "GetArticleSummariesByBoardArticleIDs", get);
    let owner = &sysop();
    let get = get_article_summaries_by_owner_id(owner, NanoTS(0), false, 4);
    call!(calls, "GetArticleSummariesByOwnerID", get);
    let get = get_article_summaries_by_owner_id(owner, NanoTS(5), false, 0);
    call!(calls, "GetArticleSummariesByOwnerID: from", get);
    let get = get_article_summaries_by_owner_id(owner, NanoTS(5), true, 4);
    call!(calls, "GetArticleSummariesByOwnerID: descending", get);
    let name = "GetBottomArticleSummaries";
    call!(calls, name, get_bottom_article_summaries(b));
    let name = "GetArticleSummaries";
    call!(calls, name, get_article_summaries(b, "", true, 5));
    let name = "GetArticleSummaries: from";
    call!(calls, name, get_article_summaries(b, "5@d", false, 5));
    let name = "GetArticleSummaries: descending";
    call!(calls, name, get_article_summaries(b, "5@d", true, 5));
}

async fn call_search(
    calls: &mut Calls,
    name: &str,
    keywords: &[&str],
    from: (i64, &str),
    descending: bool,
    limit: isize,
) {
    let (create_nano_ts, article_id) = (NanoTS(from.0), ArticleID::from(from.1));
    let result = get_article_summaries_by_regex(
        &board(),
        &strings(keywords),
        create_nano_ts,
        &article_id,
        descending,
        limit,
    )
    .await;
    let name = format!("GetArticleSummariesByRegex: {name}");
    calls.check(&name, result).await;
}

async fn call_searches(calls: &mut Calls) {
    let start = (0, "");
    let from = (6, "a");
    call_search(calls, "no keyword", &[], start, false, 1).await;
    call_search(calls, "limit 0", &["x"], start, false, 0).await;
    let keywords = ["^.*$", "a(b"];
    call_search(calls, "special characters", &keywords, start, false, 2).await;
    let keywords = ["一二三四五六", "", "1234567"];
    call_search(calls, "long keywords", &keywords, from, false, 2).await;
    call_search(calls, "descending", &["x"], from, true, 2).await;
    call_search(calls, "ab", &["ab"], start, true, 1).await;

    let same_words: Vec<ArticleSummaryWithRegex> = (0..4)
        .map(|i| ArticleSummaryWithRegex {
            bboard_id: board(),
            article_id: ArticleID(format!("w{i}")),
            title_regex: strings(&["一二三四五"]).into(),
            create_time: NanoTS(i / 2 + 7),
            ..Default::default()
        })
        .collect();
    let update = update_article_summary_with_regexes(&same_words, NanoTS(1));
    let name = "UpdateArticleSummaryWithRegexes: same words";
    call!(calls, name, update);
    let keywords = ["一二三四五六"];
    call_search(calls, "rounds", &keywords, start, false, 1).await;
    call_search(calls, "descending rounds", &keywords, start, true, 1).await;
}

async fn call_article_deletes(calls: &mut Calls) {
    let b = &board();
    call!(calls, "ResetArticleIsBottom", reset_article_is_bottom(b));
    let both = ids(&["a", "b"]);
    call!(
        calls,
        "DeleteArticles",
        delete_articles(b, &both, NanoTS(20))
    );
    let name = "DeleteArticles: nil";
    call!(calls, name, delete_articles(b, &Slice::nil(), NanoTS(20)));
    let name = "DeleteArticlesByBoardID";
    call!(calls, name, delete_articles_by_board_id(b, NanoTS(21)));
}

async fn call_comments(calls: &mut Calls) {
    let (b, a) = (&board(), &ArticleID::from("a"));
    let comment_1 = &CommentID::from("1");

    call!(
        calls,
        "UpdateComments: none",
        update_comments(&[], NanoTS(1))
    );
    let two_blocks = numbered_comments(MAX_COMMENT_BLOCK.get() + 1);
    let name = "UpdateComments: two blocks";
    call!(calls, name, update_comments(&two_blocks, NanoTS(1)));
    let name = "UpdateComments: two blocks again";
    call!(calls, name, update_comments(&two_blocks, NanoTS(1)));
    let comment = |id: &str, update_nano_ts| Comment {
        bboard_id: board(),
        article_id: a.clone(),
        comment_id: id.into(),
        update_nano_ts: NanoTS(update_nano_ts),
        ..Default::default()
    };
    let one_is_new = [comment("new", 0), comment("1", 2)];
    let name = "UpdateComments: one is new";
    call!(calls, name, update_comments(&one_is_new, NanoTS(2)));

    let both = &ids(&["1", "2"]);
    let unknown = "unknown".into();
    let get = get_comment_map_by_comment_ids(b, &unknown, both);
    call!(calls, "GetCommentMapByCommentIDs", get);
    let get = get_comments(b, a, NanoTS(0), comment_1, false, 3);
    call!(calls, "GetComments", get);
    let get = get_comments(b, a, NanoTS(1), comment_1, false, 0);
    call!(calls, "GetComments: from", get);
    let get = get_comments(b, a, NanoTS(1), comment_1, true, 3);
    call!(calls, "GetComments: descending", get);
    call!(calls, "CountComments", count_comments(b, a));
    call!(calls, "GetAllCommentDBCSs", get_all_comment_dbcss(b, a));
    call!(calls, "GetAllCommentMD5s", get_all_comment_md5s(b, a));
    let one = ids(&["1"]);
    let get = get_comment_sort_time_map_by_comment_ids(b, a, &one);
    call!(calls, "GetCommentSortTimeMapByCommentIDs", get);
    let get = get_comment_summaries(b, a, NanoTS(1), NanoTS(2));
    call!(calls, "GetCommentSummaries", get);
    let owner = &sysop();
    let get = get_basic_comment_summaries_by_owner_id(owner, NanoTS(0), false, 3);
    call!(calls, "GetBasicCommentSummariesByOwnerID", get);
    let get = get_basic_comment_summaries_by_owner_id(owner, NanoTS(1), false, 3);
    call!(calls, "GetBasicCommentSummariesByOwnerID: from", get);
    let get = get_basic_comment_summaries_by_owner_id(owner, NanoTS(1), true, 3);
    let name = "GetBasicCommentSummariesByOwnerID: descending";
    call!(calls, name, get);

    let update = update_comment_summaries(b, a, &[], NanoTS(3));
    call!(calls, "UpdateCommentSummaries: none", update);
    let two_blocks = numbered_comment_summaries(MAX_COMMENT_SUMMARY_BLOCK.get() + 1);
    let update = update_comment_summaries(b, a, &two_blocks, NanoTS(3));
    call!(calls, "UpdateCommentSummaries: two blocks", update);
    let none = Slice::nil();
    let remove = remove_comment_ids(b, a, &none, NanoTS(4), "reason");
    call!(calls, "RemoveCommentIDs: none", remove);
    let remove = remove_comment_ids(b, a, both, NanoTS(4), "reason");
    call!(calls, "RemoveCommentIDs", remove);
    call!(calls, "RecoverCommentIDs: none", recover_comment_ids(&[]));
    let queries = ["1", "2"].map(|id| CommentQuery {
        bboard_id: board(),
        article_id: a.clone(),
        comment_id: id.into(),
    });
    call!(calls, "RecoverCommentIDs", recover_comment_ids(&queries));
    let articles = ids(&["a", "b"]);
    let delete = delete_comments_by_articles(b, &articles, NanoTS(5));
    call!(calls, "DeleteCommentsByArticles", delete);
}

async fn call_content_blocks(calls: &mut Calls) {
    let (b, a, c) = (&board(), &ArticleID::from("a"), &ContentID::from("c"));

    let name = "UpdateContentBlocks: none";
    call!(calls, name, update_content_blocks(&[], NanoTS(1)));
    let two_blocks = numbered_content_blocks(MAX_CONTENT_BLOCK + 1, 1);
    let name = "UpdateContentBlocks: two blocks";
    call!(calls, name, update_content_blocks(&two_blocks, NanoTS(1)));
    let name = "UpdateContentBlocks: two blocks again";
    call!(calls, name, update_content_blocks(&two_blocks, NanoTS(1)));
    let newer = numbered_content_blocks(1, 2);
    let name = "UpdateContentBlocks";
    call!(calls, name, update_content_blocks(&newer, NanoTS(2)));
    call!(calls, "GetContentBlock", get_content_block(b, a, c, 1));
    let name = "GetContentBlock: unknown";
    call!(calls, name, get_content_block(b, a, c, 100));
    call!(calls, "GetContentBlocks", get_content_blocks(b, a, c, 1, 2));
    call!(
        calls,
        "GetAllContentBlocks",
        get_all_content_blocks(b, a, c)
    );

    let a = &ManArticleID::from("a");
    let blocks = numbered_content_blocks(1, 1);
    let name = "UpdateManContentBlocks";
    call!(calls, name, update_man_content_blocks(&blocks, NanoTS(1)));
    call!(
        calls,
        "GetManContentBlock",
        get_man_content_block(b, a, c, 0)
    );
    let name = "GetManContentBlocks";
    call!(calls, name, get_man_content_blocks(b, a, c, 1, 2));
    let name = "GetAllManContentBlocks";
    call!(calls, name, get_all_man_content_blocks(b, a, c));
}

async fn call_man_articles(calls: &mut Calls) {
    let (b, level) = (&board(), &ManArticleID::from("D1"));
    let id = &ManArticleID::from("D1/M.1234567890.A.ABC");

    let name = "UpdateManArticleSummaries: none";
    call!(calls, name, update_man_article_summaries(&[], NanoTS(1)));
    let new = man_summaries(1, 1);
    let name = "UpdateManArticleSummaries: new";
    call!(calls, name, update_man_article_summaries(&new, NanoTS(1)));
    let one_is_new = man_summaries(2, 2);
    let update = update_man_article_summaries(&one_is_new, NanoTS(2));
    call!(calls, "UpdateManArticleSummaries: one is new", update);
    let info = ManArticleContentInfo::default();
    let new = "new".into();
    let update = update_man_article_content_info(b, &new, &info);
    call!(calls, "UpdateManArticleContentInfo: new", update);
    let info = ManArticleContentInfo {
        content_id: "c".into(),
        content_update_nano_ts: NanoTS(3),
        ..Default::default()
    };
    let update = update_man_article_content_info(b, id, &info);
    call!(calls, "UpdateManArticleContentInfo", update);
    let name = "GetManArticleContentInfo";
    call!(calls, name, get_man_article_content_info(b, id, false));
    let name = "GetManArticleContentInfo: content";
    call!(calls, name, get_man_article_content_info(b, id, true));
    let update = update_man_article_content_mtime(b, id, NanoTS(4));
    call!(calls, "UpdateManArticleContentMTime", update);
    let name = "GetManArticleContentMTime";
    call!(calls, name, get_man_article_content_mtime(b, id));
    let name = "GetManArticleDetailSummary";
    call!(calls, name, get_man_article_detail_summary(b, id));
    let name = "GetManArticleDetailSummaries";
    call!(calls, name, get_man_article_detail_summaries(b, level));
    let name = "GetManArticleSummaries";
    call!(calls, name, get_man_article_summaries(b, level));
    let name = "RemoveManArticleSummaries";
    call!(calls, name, remove_man_article_summaries(b, level, 1));
}

async fn call_ranks(calls: &mut Calls) {
    let (b, a, owner) = (&board(), &ArticleID::from("a"), &sysop());
    let both = &ids(&["a", "b"]);

    let name = "UpdateRank: new";
    call!(calls, name, update_rank(b, a, owner, 1, NanoTS(1)));
    let name = "UpdateRank";
    call!(calls, name, update_rank(b, a, owner, -1, NanoTS(2)));
    let name = "UpdateRank: older";
    call!(calls, name, update_rank(b, a, owner, 1, NanoTS(2)));
    call!(calls, "SumRank", sum_rank(b, a));
    let name = "SumRankByBoardID";
    call!(calls, name, sum_rank_by_board_id(b, &Slice::nil()));
    let name = "SumRankByBoardID: no article";
    call!(calls, name, sum_rank_by_board_id(b, &vec![].into()));
    let name = "SumRankByBoardID: articles";
    call!(calls, name, sum_rank_by_board_id(b, both));
    call!(calls, "DeleteRanks", delete_ranks(b, both, NanoTS(3)));
    call!(
        calls,
        "FindUserArticles",
        find_user_articles(owner, b, both)
    );
}
