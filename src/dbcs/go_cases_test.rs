//! Compares the functions of this package with the results of the Go version, from
//! `tools/export-fixtures dbcs`. The file of `tools/export-fixtures dbcs-cases` has as many random
//! cases as needed; it is read instead when its path is in `DBCS_CASES`.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufReader, Read};
use std::panic::{AssertUnwindSafe, catch_unwind};

use md5::{Digest, Md5};

use super::comment::*;
use super::content::*;
use super::content_block::parse_content_blocks;
use super::content_str::parse_content_str;
use super::dbcs::*;
use super::dbcs_utf8::*;
use super::edit_distance::*;
use super::edit_script::append_linear_space_ed_ops;
use super::first_comments::{parse_first_comments, split_first_comments};
use super::infer_timestamp::*;
use super::integrate_comments::integrate_comments;
use super::match_comment::{match_comment, match_comment_type};
use super::match_comment_str::{match_comment_str, match_comment_type_str};
use super::split_article_signature_comments_dbcs::*;
use super::split_article_signature_comments_dbcs_str::*;
use super::testinit::setup_test;
use super::utils::md5sum;
use crate::gocompat::bson::{RawValue, elements};
use crate::gocompat::{Bytes, GoString, GoValue, Slice};
use crate::pttbbs::bbs::{ArticleID, BBoardID, UUserID};
use crate::schema::{Comment, CommentMD5, remove_comment_ids, update_comments};
use crate::testutil::block_on;
use crate::types::{Color, NanoTS, Rune};

const CASES_ENV: &str = "DBCS_CASES";
const BINARY: u8 = 5;

struct Case {
    function: String,
    document: Vec<u8>,
}

impl Case {
    fn arg<T: GoValue + Default>(&self, idx: usize) -> T {
        let mut arg = T::default();
        arg.bson_decode(field(&self.document, &idx.to_string()).expect("the argument exists"))
            .unwrap();
        arg
    }

    /// The bytes of an argument that is `[]byte` or `string` in Go.
    fn text(&self) -> Vec<u8> {
        let value = field(&self.document, "0").unwrap();
        if value.element_type == BINARY {
            return self.arg::<Bytes>(0).to_vec();
        }
        self.arg::<GoString>(0).as_bytes().to_vec()
    }
}

fn field<'a>(document: &'a [u8], name: &str) -> Option<RawValue<'a>> {
    elements(document)
        .unwrap()
        .map(Result::unwrap)
        .find(|(key, _)| key == name)
        .map(|(_, value)| value)
}

/// The type and the BSON of each value, like `encodeValues` in `tools/dbcs/cases_test.go`.
#[derive(Default)]
struct Results(Vec<u8>);

impl Results {
    fn add(&mut self, value: &dyn GoValue) {
        let mut data = Vec::new();
        let element_type = value.bson_encode(&mut data).unwrap();
        self.0.push(element_type);
        self.0.extend(data);
    }
}

macro_rules! results {
    ($($value:expr),+ $(,)?) => {{
        let mut results = Results::default();
        $(results.add(&$value);)+
        results
    }};
}

/// `string(text)`
fn string(text: &[u8]) -> GoString {
    text.into()
}

fn bytes(text: Option<&[u8]>) -> Bytes {
    text.map(<[u8]>::to_vec).into()
}

/// An index that is -1 in Go when there is none.
fn index(idx: Option<usize>) -> isize {
    idx.map_or(-1, |idx| idx as isize)
}

fn indexes(idxes: Vec<usize>) -> Slice<isize> {
    let idxes: Vec<_> = idxes.into_iter().map(|idx| idx as isize).collect();
    idxes.into()
}

fn op_values(ops: impl Iterator<Item = EDOp>) -> Slice<isize> {
    ops.map(|op| op.0 as isize).collect::<Vec<_>>().into()
}

fn parsed_content<T: GoValue>(got: ParsedContent<T>) -> Results {
    results![
        got.content,
        got.content_prefix,
        got.content_md5,
        got.ip,
        got.host,
        got.bbs,
        got.signature_md5,
        got.signature_dbcs,
        got.comments_dbcs
    ]
}

/// `storeVersions` in `tools/dbcs/cases_test.go`
async fn store_versions(
    article_id: ArticleID,
    versions: Slice<GoString>,
    create_time: NanoTS,
    mtime: NanoTS,
) -> Results {
    let board_id = BBoardID::from("board");
    let owner_id = UUserID::from("testOwner");
    let mut results = Results::default();
    let mut md5 = String::new();
    for (idx, version) in versions.iter().enumerate() {
        let version = version.as_bytes();
        let update_time = NanoTS(2_000_000_000_000_000_000 + 10 * idx as i64);
        let first = parse_first_comments(
            &board_id,
            &article_id,
            &owner_id,
            create_time,
            mtime,
            version,
            &md5,
        )
        .await
        .unwrap();
        results.add(&first.first_comments);
        results.add(&first.first_comments_md5);
        results.add(&bytes(first.the_rest_comments_dbcs));
        results.add(&false);
        md5 = first.first_comments_md5;
        update_comments(&first.first_comments, update_time)
            .await
            .unwrap();

        let integrate = async |is_forward_only: bool, is_last_align_end: bool| {
            integrate_comments(
                &board_id,
                &article_id,
                parse_comments(&owner_id, version, version),
                create_time,
                mtime,
                is_forward_only,
                is_last_align_end,
            )
            .await
            .unwrap()
        };
        let (to_add, to_delete) = integrate(true, false).await;
        results.add(&to_add);
        results.add(&to_delete);
        results.add(&false);

        let (to_add, to_delete) = integrate(false, true).await;
        results.add(&to_add);
        results.add(&to_delete);
        results.add(&false);
        let ids = to_delete
            .iter()
            .map(|each| each.comment_id.clone())
            .collect::<Vec<_>>()
            .into();
        let update_time = NanoTS(update_time.0 + 1);
        remove_comment_ids(&board_id, &article_id, &ids, update_time, "not-in-file")
            .await
            .unwrap();
        update_comments(&to_add, update_time).await.unwrap();
    }
    results
}

fn call(case: &Case) -> Results {
    match case.function.as_str() {
        "ParseContent" => parsed_content(parse_content(&case.text(), &case.arg::<String>(1))),
        "ParseContentStr" => {
            let md5: String = case.arg(1);
            parsed_content(parse_content_str(&case.text(), &md5, case.arg(2)))
        }
        "splitArticleSignatureCommentsDBCS" => {
            let text = case.text();
            let parts = split_article_signature_comments_dbcs(&text);
            results![
                string(parts.article),
                bytes(parts.signature),
                bytes(parts.comments)
            ]
        }
        "splitArticleSignatureCommentsDBCSStr" => {
            let text = case.text();
            let parts = split_article_signature_comments_dbcs_str(&text);
            results![
                string(parts.article),
                string(parts.signature.unwrap_or_default()),
                string(parts.comments.unwrap_or_default())
            ]
        }
        "tryGetSimpleSignatureIdxes" => {
            results![indexes(try_get_simple_signature_idxes(&case.text()))]
        }
        "tryGetSimpleSignatureIdxesStr" => {
            results![indexes(try_get_simple_signature_idxes_str(&case.text()))]
        }
        "isSimpleSignatureWithFrom" => {
            let n_bytes = is_simple_signature_with_from(&case.text());
            results![n_bytes.is_some(), n_bytes.unwrap_or(0) as isize]
        }
        "isSimpleSignatureWithFromStr" => {
            let n_bytes = is_simple_signature_with_from_str(&case.text());
            results![n_bytes.is_some(), n_bytes.unwrap_or(0) as isize]
        }
        "MatchComment" => results![index(match_comment(&case.text()))],
        "MatchCommentStr" => results![index(match_comment_str(&case.text()))],
        "MatchCommentType" => {
            let text = case.text();
            let (the_type, rest) = match_comment_type(&text);
            results![the_type, string(rest)]
        }
        "MatchCommentTypeStr" => {
            let text = case.text();
            let (the_type, rest) = match_comment_type_str(&text);
            results![the_type, string(rest)]
        }
        "Md5sum" => results![md5sum(&case.text())],
        "splitFirstComments" => {
            let text = case.text();
            let (first_comments, the_rest) = split_first_comments(&text);
            results![bytes(first_comments), bytes(the_rest)]
        }
        "parseSignatureIPHostBBS" => {
            let got = parse_signature_ip_host_bbs(&dbcs_to_utf8(&case.text()));
            results![got.ip, got.host, got.bbs]
        }
        "parseIPHostBBS0" => {
            let (ip, host) = parse_ip_host_bbs0(&case.text());
            results![ip, host]
        }
        "parseContentPrefix" => {
            let (content, prefix) = parse_content_prefix(dbcs_to_utf8(&case.text()));
            results![content, prefix]
        }
        "ParseContentBlocks" => {
            let (content_id, blocks) = parse_content_blocks(
                &"board".into(),
                &"article".into(),
                case.arg(0),
                "md5",
                case.arg(1),
            );
            results![content_id, blocks]
        }
        "IntegrateComments" => block_on(store_versions(
            case.arg(0),
            case.arg(1),
            case.arg(2),
            case.arg(3),
        )),
        function => call_dbcs(function, case)
            .or_else(|| call_comment(function, case))
            .or_else(|| call_edit_distance(function, case))
            .unwrap_or_else(|| panic!("unknown function: {function}")),
    }
}

fn call_dbcs(function: &str, case: &Case) -> Option<Results> {
    let results = match function {
        "dbcsToBig5" => results![dbcs_to_big5(&case.text())],
        "dbcsToBig5PerLine" => {
            let (line, color) = dbcs_to_big5_per_line(&case.text(), case.arg(1));
            results![line, color]
        }
        "dbcsToBig5PurifyColor" => results![dbcs_to_big5_purify_color(&case.text())],
        "dbcsParseColor" => {
            let (color, n_bytes) = dbcs_parse_color(&case.text());
            results![color, n_bytes as isize]
        }
        "dbcsIntegrateColor" => results![dbcs_integrate_color(case.arg(0), case.arg(1))],
        "dbcsToUtf8" => results![dbcs_to_utf8(&case.text())],
        "dbcsToUtf8PerLine" => {
            let (line, color) = dbcs_to_utf8_per_line(&case.text(), case.arg(1));
            results![line, color]
        }
        "dbcsToUtf8PerLineIndexM" => {
            let idx: isize = case.arg(1);
            results![index(dbcs_to_utf8_per_line_index_m(
                &case.text(),
                idx as usize
            ))]
        }
        "dbcsToUtf8PerLineParseColor" => {
            let (color, is_color1): (Color, bool) =
                dbcs_to_utf8_per_line_parse_color(&case.text(), case.arg(1));
            results![color, is_color1, false]
        }
        "dbcsToUtf8PerLineNextUtf8" => {
            results![string(dbcs_to_utf8_per_line_next_utf8(&case.text()))]
        }
        "Utf8ToDBCS" => {
            let mut runes: Slice<Slice<Option<Rune>>> = case.arg(0);
            let dbcs = utf8_to_dbcs(&mut runes);
            results![dbcs, runes]
        }
        _ => return None,
    };
    Some(results)
}

fn call_comment(function: &str, case: &Case) -> Option<Results> {
    let results = match function {
        "ParseComments" => {
            let all_comments: Bytes = case.arg(1);
            results![parse_comments(
                &"testOwner".into(),
                &case.text(),
                &all_comments
            )]
        }
        "parseComment" => results![parse_comment(&case.text())],
        "parseCommentEditIPCreateTime" => {
            let (ip, host, the_date) = parse_comment_edit_ip_create_time(&case.text());
            results![ip, host, the_date]
        }
        "parseCommentForwardContent" => {
            let text = case.text();
            let (content, rest) = parse_comment_forward_content(&text).unwrap_or_default();
            results![string(content), string(rest)]
        }
        "parseCommentContent" => {
            let text = case.text();
            let (content, rest) = parse_comment_content(&text);
            results![string(content), string(rest)]
        }
        "parseCommentDefaultIPCreateTime" => {
            let (ip, the_date) = parse_comment_default_ip_create_time(&case.text());
            results![ip, the_date]
        }
        "parseReply" => {
            let edit_dbcs: Bytes = case.arg(1);
            results![parse_reply(&case.text(), &edit_dbcs, &"testOwner".into())]
        }
        "parseReplyUserIPHost" => {
            let edit = parse_reply_user_ip_host(&case.text()).unwrap_or_default();
            results![
                edit.user_id,
                edit.nano_ts,
                edit.date_time,
                edit.ip,
                edit.host
            ]
        }
        "CommentUtf8ToDBCS" => {
            let mut comment: Comment = case.arg(0);
            comment_utf8_to_dbcs(&mut comment);
            results![comment]
        }
        _ => return None,
    };
    Some(results)
}

fn call_edit_distance(function: &str, case: &Case) -> Option<Results> {
    let results = match function {
        "calcEDInfos" => {
            let ed_infos = calc_ed_infos(case.arg(0), case.arg(1));
            results![op_values(ed_infos.iter().map(|each| each.op))]
        }
        "appendLinearSpaceEDInfos" => {
            let new_comments: Slice<Comment> = case.arg(0);
            let orig_comments: Slice<CommentMD5> = case.arg(1);
            let mut ops = Vec::new();
            append_linear_space_ed_ops(&mut ops, &md5s(&new_comments), &orig_md5s(&orig_comments));
            results![op_values(ops.into_iter())]
        }
        "CalcEDBlocks" => {
            let blocks = calc_ed_blocks(case.arg(0), case.arg(1), case.arg(2), case.arg(3));
            results![blocks, false]
        }
        "InferTimestamp" => {
            let mut blocks: Slice<EDBlock> = case.arg(0);
            let n_blocks = infer_timestamp(&mut blocks, case.arg(1), case.arg(2), case.arg(3));
            results![n_blocks as isize, blocks]
        }
        "EDBlock.AlignEndNanoTS" => {
            let mut block: EDBlock = case.arg(0);
            block.align_end_nano_ts();
            results![block]
        }
        "EDBlock.BackwardInferTS" => {
            let mut block: EDBlock = case.arg(0);
            block.backward_infer_ts(case.arg::<isize>(1) as usize, case.arg(2));
            results![block]
        }
        "forwardInferTSWithYear" => {
            let year: isize = case.arg(1);
            let (sort_time, create_time) =
                forward_infer_ts_with_year(&case.text(), year as i64, case.arg(2));
            results![sort_time, create_time]
        }
        "backwardInferTSWithYear" => {
            let year: isize = case.arg(1);
            let (sort_time, create_time) =
                backward_infer_ts_with_year(&case.text(), year as i64, case.arg(2));
            results![sort_time, create_time]
        }
        "inferTSWithYear" => {
            let year: isize = case.arg(1);
            let (nano_ts, the_type) = infer_ts_with_year(&case.text(), year as i64);
            results![nano_ts, the_type as u8]
        }
        "forwardExceedingEndNanoTS" => {
            let (idx, total): (isize, isize) = (case.arg(0), case.arg(1));
            results![forward_exceeding_end_nano_ts(
                idx as usize,
                total as usize,
                case.arg(2),
                case.arg(3)
            )]
        }
        "backwardExceedingStartNanoTS" => {
            let idx: isize = case.arg(0);
            results![backward_exceeding_start_nano_ts(
                idx as usize,
                case.arg(2),
                case.arg(3)
            )]
        }
        _ => return None,
    };
    Some(results)
}

/// The next BSON document of a file with several.
fn read_document(file: &mut impl Read) -> Option<Vec<u8>> {
    let mut document = vec![0; 4];
    if file.read(&mut document[..1]).unwrap() == 0 {
        return None;
    }
    file.read_exact(&mut document[1..]).unwrap();
    let len = i32::from_le_bytes(document[..4].try_into().unwrap());
    document.resize(len as usize, 0);
    file.read_exact(&mut document[4..]).unwrap();
    Some(document)
}

#[test]
fn the_functions_return_what_go_returns() {
    let _state = setup_test();
    let path =
        std::env::var(CASES_ENV).unwrap_or_else(|_| "tests/fixtures/dbcs/cases.bson".to_string());
    let mut file = BufReader::new(File::open(&path).unwrap_or_else(|e| panic!("{path}: {e}")));

    // The cases, those that panic, and those that differ, of each function.
    let mut counts: BTreeMap<String, [usize; 3]> = BTreeMap::new();
    let mut first_failure = None;
    while let Some(document) = read_document(&mut file) {
        let arguments = field(&document, "case").unwrap().data.to_vec();
        let mut function = GoString::default();
        function
            .bson_decode(field(&arguments, "function").unwrap())
            .unwrap();
        let case = Case {
            function: function.to_string(),
            document: arguments,
        };
        let got = catch_unwind(AssertUnwindSafe(|| call(&case))).map(|results| results.0);

        let decode = |value: RawValue| {
            let mut bytes = Bytes::nil();
            bytes.bson_decode(value).unwrap();
            bytes
        };
        let (expected, got) = match field(&document, "md5") {
            Some(md5) => (
                decode(md5),
                Bytes::from(got.ok().map(|results| Md5::digest(results).to_vec())),
            ),
            None => (
                decode(field(&document, "results").unwrap()),
                Bytes::from(got.ok()),
            ),
        };

        let count = counts.entry(case.function.clone()).or_default();
        count[0] += 1;
        count[1] += expected.is_nil() as usize;
        if got != expected {
            count[2] += 1;
            let text = case.document.escape_ascii();
            first_failure.get_or_insert_with(|| {
                format!(
                    "{}: {text}\n got: {}\nwant: {}",
                    case.function,
                    got.escape_ascii(),
                    expected.escape_ascii()
                )
            });
        }
    }

    for (function, [n_cases, n_panics, n_failed]) in &counts {
        eprintln!("{function}: {n_cases} cases, {n_panics} panics, {n_failed} failed");
    }
    assert!(!counts.is_empty());
    if let Some(failure) = first_failure {
        panic!("{failure}");
    }
}
