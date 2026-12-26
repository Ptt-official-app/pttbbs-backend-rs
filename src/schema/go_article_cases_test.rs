//! Compares the functions that do not use a database with the results of the Go version, which come
//! from `tools/schema/article_cases_test.go`.

use mongodb::bson::{Bson, Document};

use super::*;
use crate::boardd::Post;
use crate::go_struct;
use crate::gocompat::bson::to_document;
use crate::gocompat::structs::GoStruct;
use crate::gocompat::{Bytes, GoValue, Slice};
use crate::mand::Entry;
use crate::pttbbs::bbs;
use crate::pttbbs::ptttype::{FileMode, SubjectType};
use crate::pttbbs::types::Time4;
use crate::testutil::fixture;
use crate::types::NanoTS;
use crate::types::testinit::set_is_test;

fn cases<T: GoValue + Default>(name: &str) -> Vec<T> {
    let cases: Slice<T> = fixture::bson_var("schema/article_cases.bson", name);
    assert!(!cases.is_empty());
    cases.into_vec()
}

go_struct! {
    #[derive(Debug)]
    struct TitleCase {
        title: String => Title bson: "title";
        subject_type: SubjectType => SubjectType bson: "subject_type";
        with_class: String => WithClass bson: "with_class";
        class: String => Class bson: "class";
        real_title: String => RealTitle bson: "real_title";
        regex: Slice<String> => Regex bson: "regex";
    }

    #[derive(Debug)]
    struct SearchCase {
        title: String => Title bson: "title";
        keywords: Slice<String> => Keywords bson: "keywords";
        create_nano_ts: NanoTS => CreateNanoTS bson: "create_nano_ts";
        descending: bool => Descending bson: "descending";
        is_to_validate: bool => IsToValidate bson: "is_to_validate";
        is_valid: bool => IsValid bson: "is_valid";
        first_pattern: String => FirstPattern bson: "first_pattern";
        query: Bson => Query bson: "query";
    }

    #[derive(Debug)]
    struct PostCase {
        filename: String => Filename bson: "filename";
        title: String => Title bson: "title";
        modified_nsec: i64 => ModifiedNsec bson: "modified_nsec";
        num_ratings: i32 => NumRatings bson: "num_recommends";
        filemode: i32 => Filemode bson: "filemode";
        summary: Option<ArticleSummaryWithRegex> => Summary bson: "summary";
    }

    #[derive(Debug)]
    struct SummaryCase {
        create_time: i32 => CreateTime bson: "create_time";
        mtime: i32 => MTime bson: "mtime";
        is_deleted: bool => IsDeleted bson: "is_deleted";
        recommend: i32 => Recommend bson: "recommend";
        money: i32 => Money bson: "money";
        filemode: i32 => Filemode bson: "filemode";
        full_title: Bytes => FullTitle bson: "full_title";
        class: Bytes => Class bson: "class";
        real_title: Bytes => RealTitle bson: "real_title";
        subject_type: SubjectType => SubjectType bson: "subject_type";
        summary: ArticleSummary => Summary bson: "summary";
        with_regex: ArticleSummaryWithRegex => WithRegex bson: "with_regex";
        edit: ArticleEditSummary => Edit bson: "edit";
    }

    #[derive(Debug)]
    struct EntryCase {
        path: String => Path bson: "path";
        summary: ManArticleSummary => Summary bson: "summary";
    }

    #[derive(Debug)]
    struct CommentCase {
        comment: Comment => Comment bson: "comment";
        sort_time: NanoTS => SortTime bson: "sort_time";
        clean_reply: Comment => CleanReply bson: "clean_reply";
        clean_comment: Comment => CleanComment bson: "clean_comment";
    }

    #[derive(Debug)]
    struct BlockCase {
        len: isize => Len bson: "len";
        block: isize => Block bson: "block";
    }
}

#[test]
fn titles_are_parsed_like_in_go() {
    for case in cases::<TitleCase>("titles") {
        let title = case.title.as_str();
        let with_class = (case.subject_type, case.with_class.as_str());
        assert_eq!(parse_subject_ex(title), with_class, "{title:?}");
        let expected = (case.class.as_str(), case.real_title.as_str());
        assert_eq!(parse_title(title), expected, "{title:?}");
        assert_eq!(article_title_to_title_regex(title), case.regex, "{title:?}");
    }
}

#[test]
fn searches_are_those_of_go() {
    let board: bbs::BBoardID = "1_board".into();
    for case in cases::<SearchCase>("searches") {
        let keywords = &case.keywords;
        assert_eq!(is_to_validate(keywords), case.is_to_validate, "{case:?}");
        assert_eq!(is_valid_title(&case.title, keywords), case.is_valid);
        let (first_pattern, patterns) = pattern_list(&board, keywords);
        assert_eq!(first_pattern, case.first_pattern, "{case:?}");
        let query = search_query(
            &board,
            &first_pattern,
            &patterns,
            case.create_nano_ts,
            &"a".into(),
            case.descending,
        );
        let query = Bson::Document(to_document(&query).unwrap());
        assert_eq!(format!("{query:?}"), format!("{:?}", case.query));
    }
}

#[test]
fn posts_become_the_summaries_of_go() {
    let mut without_time = 0;
    for (i, case) in cases::<PostCase>("posts").into_iter().enumerate() {
        let post = Post {
            filename: case.filename.clone(),
            title: case.title.clone(),
            modified_nsec: case.modified_nsec,
            num_ratings: case.num_ratings,
            owner: "SYSOP".to_string(),
            filemode: case.filemode,
            ..Default::default()
        };
        let got = new_article_summary_with_regex_from_pb_article(
            &"1_board".into(),
            &post,
            NanoTS(5),
            i % 2 == 0,
        );
        assert_eq!(got, case.summary, "{post:?}");
        without_time += usize::from(got.is_none());
    }
    assert_ne!(without_time, 0);
}

#[test]
fn article_summaries_become_those_of_go() {
    // It loads the Big5 tables.
    let _state = set_is_test();
    for (i, case) in cases::<SummaryCase>("summaries").into_iter().enumerate() {
        let summary = bbs::ArticleSummary {
            bboard_id: "1_board".into(),
            article_id: "a".into(),
            is_deleted: case.is_deleted,
            create_time: Time4(case.create_time),
            mtime: Time4(case.mtime),
            recommend: case.recommend as i8,
            owner: "SYSOP".into(),
            full_title: case.full_title.clone(),
            money: case.money,
            filemode: FileMode(case.filemode as u8),
            class: case.class.clone(),
            idx: "idx".into(),
            real_title: case.real_title.clone(),
            subject_type: case.subject_type,
            ..Default::default()
        };
        assert_eq!(ArticleSummary::new(&summary, NanoTS(5)), case.summary);
        let with_regex = ArticleSummaryWithRegex::new(&summary, NanoTS(6), i % 2 == 0);
        assert_eq!(with_regex, case.with_regex);
        let edit = ArticleEditSummary::new(
            NanoTS(7),
            &case.real_title,
            &case.full_title,
            &case.class,
            NanoTS(8),
        );
        assert_eq!(edit, case.edit);
    }
}

#[test]
fn entries_become_the_man_article_summaries_of_go() {
    for (i, case) in cases::<EntryCase>("entries").into_iter().enumerate() {
        let entry = Entry {
            path: case.path.clone(),
            title: "標題".to_string(),
            is_dir: i % 2 == 0,
            ..Default::default()
        };
        let got = new_man_article_summary_from_pb(
            &entry,
            &"1_board".into(),
            &"D1".into(),
            NanoTS(9),
            i as isize,
        );
        assert_eq!(got, case.summary);
    }
}

#[test]
fn comments_are_cleaned_like_in_go() {
    for case in cases::<CommentCase>("comments") {
        let mut comment = case.comment;
        comment.clean_reply();
        assert_eq!(comment, case.clean_reply);
        comment.clean_comment();
        comment.set_sort_time(case.sort_time);
        assert_eq!(comment, case.clean_comment);
    }
}

#[test]
fn blocks_have_the_length_of_go() {
    for case in cases::<BlockCase>("blocks") {
        assert_eq!(get_block(case.len, 5), case.block, "{}", case.len);
    }
}

#[test]
fn documents_have_the_fields_of_go() {
    let mut empty = Document::new();
    let mut fields = Document::new();
    macro_rules! describe {
        ($($name:ident),*) => {
            $(
                let value = $name::default();
                let tags = value.fields().iter();
                let tags = tags.map(|field| format!("{} {}", field.go_name, field.tag("bson")));
                fields.insert(stringify!($name), tags.collect::<Vec<_>>());
                empty.insert(stringify!($name), to_document(&value).unwrap());
            )*
        };
    }
    describe!(
        Article,
        ArticleQuery,
        ArticleCreateQuery,
        ArticleComments,
        ArticleContentInfo,
        ArticleContentMTime,
        ArticleIsDeleted,
        ArticleDetailSummary,
        ArticleEditSummary,
        ArticleFirstComments,
        ArticleNComments,
        ArticlePermInfo,
        ArticleRank,
        ArticleSummary,
        ArticleSummaryWithRegex,
        Comment,
        CommentQuery,
        CommentArticleQuery,
        CommentDBCS,
        CommentIsDeleted,
        CommentMD5,
        CommentSortTime,
        CommentSummary,
        ContentBlock,
        ContentBlockQuery,
        ManArticle,
        ManArticleQuery,
        ManArticleContentInfo,
        ManArticleContentMTime,
        ManArticleDetailSummary,
        ManArticleSummary,
        Rank,
        RankAgged,
        RankIsDeleted,
        UserArticle
    );
    for (name, got) in [("empty", empty), ("fields", fields)] {
        let expected: Bson = fixture::bson_var("schema/article_cases.bson", name);
        for (name, expected) in expected.as_document().unwrap() {
            // The text also shows the order of the fields.
            let got = got.get(name).unwrap();
            assert_eq!(format!("{got:?}"), format!("{expected:?}"), "{name}");
        }
    }
}
