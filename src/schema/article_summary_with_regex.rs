use super::utils::{create_missing, none_if_no_documents, updated_before};
use super::*;
use crate::boardd::Post;
use crate::db::UpdatePair;
use crate::go_struct;
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::{
    self, ArticleID, BBoardID, UUserID, serialize_article_idx_str, to_article_id,
};
use crate::pttbbs::ptttype::{
    FileMode, Filename_t, SUBJECT_FORWARD, SUBJECT_NORMAL, SUBJECT_REPLY, SubjectType,
};
use crate::types::{BoardArticleID, NanoTS, big5_to_utf8, time4_to_nano_ts, to_board_article_id};

go_struct! {
    /// ArticleSummaryWithRegex
    #[derive(Debug, Clone, PartialEq)]
    pub struct ArticleSummaryWithRegex {
        pub bboard_id: BBoardID => BBoardID bson: "bid";
        pub article_id: ArticleID => ArticleID bson: "aid";
        pub board_article_id: BoardArticleID => BoardArticleID bson: "baid";

        pub is_deleted: bool => IsDeleted bson: "deleted,omitempty";
        pub create_time: NanoTS => CreateTime bson: "create_time_nano_ts";
        pub mtime: NanoTS => MTime bson: "mtime_nano_ts";

        pub recommend: isize => Recommend bson: "recommend";
        pub owner: UUserID => Owner bson: "owner";
        pub full_title: String => FullTitle bson: "full_title";
        pub title: String => Title bson: "title";
        pub money: isize => Money bson: "money";
        pub class: String => Class bson: "class";
        pub filemode: FileMode => Filemode bson: "mode";

        pub title_regex: Slice<String> => TitleRegex bson: "title_regex";

        pub idx: String => Idx bson: "pttidx";

        pub update_nano_ts: NanoTS => UpdateNanoTS bson: "update_nano_ts";

        /// n_comments is read-only in article-summary.
        pub n_comments: isize => NComments bson: "n_comments,omitempty";

        /// 評價, read-only
        pub rank: isize => Rank bson: "rank,omitempty";

        pub subject_type: SubjectType => SubjectType bson: "subject_type";

        pub is_bottom: bool => IsBottom bson: "is_bottom";
    }
}

/// no n_comments in bbs.ArticleSummary from backend.
///
/// None if the filename has no create time.
pub fn new_article_summary_with_regex_from_pb_article(
    board_id: &BBoardID,
    a_b: &Post,
    update_nano_ts: NanoTS,
    is_bottom: bool,
) -> Option<ArticleSummaryWithRegex> {
    let filename = Filename_t::new(a_b.filename.as_bytes());
    let article_id = to_article_id(&filename);
    let create_time = filename.create_time().ok()?;

    let (subject_type, real_title_with_class) = parse_subject_ex(&a_b.title);
    let (the_class, title) = parse_title(real_title_with_class);
    let idx = serialize_article_idx_str(&bbs::ArticleSummary {
        article_id: article_id.clone(),
        create_time,
        ..Default::default()
    });

    Some(ArticleSummaryWithRegex {
        bboard_id: board_id.clone(),
        board_article_id: to_board_article_id(board_id, &article_id),
        article_id,

        is_deleted: false,
        create_time: time4_to_nano_ts(create_time),
        mtime: NanoTS(a_b.modified_nsec),
        recommend: a_b.num_ratings as isize,
        owner: a_b.owner.as_str().into(),
        full_title: a_b.title.clone(),
        title: title.to_string(),
        class: the_class.to_string(),
        filemode: FileMode(a_b.filemode as u8),

        title_regex: article_title_to_title_regex(title),

        subject_type,

        update_nano_ts,
        idx,
        is_bottom,
        ..Default::default()
    })
}

/// Strips the marks of replies and forwards. The first one is the type of the subject.
pub(super) fn parse_subject_ex(full_title: &str) -> (SubjectType, &str) {
    let mut subject_type = None;

    let mut full_title = full_title.trim();
    while !full_title.is_empty() {
        let has_prefix = |prefix: &str| {
            full_title.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
        };
        let (prefix, the_type) = if has_prefix(STR_REPLY) {
            (STR_REPLY, SUBJECT_REPLY)
        } else if has_prefix(STR_FORWARD) {
            (STR_FORWARD, SUBJECT_FORWARD)
        } else if full_title.starts_with(STR_LEGACY_FORWARD) {
            (STR_LEGACY_FORWARD, SUBJECT_FORWARD)
        } else {
            break;
        };
        subject_type.get_or_insert(the_type);
        full_title = full_title[prefix.len()..].trim();
    }

    (subject_type.unwrap_or(SUBJECT_NORMAL), full_title)
}

/// Splits off the class, which fills four columns between the brackets: `[閒聊]`, `[NBA ]`.
pub(super) fn parse_title(real_title_with_class: &str) -> (&str, &str) {
    let real_title_with_class = real_title_with_class.trim();
    let without_class = ("", real_title_with_class);
    let Some(rest) = real_title_with_class.strip_prefix('[') else {
        return without_class;
    };

    let mut count = 0;
    for (idx, each) in rest.char_indices() {
        if count >= 4 {
            if count > 4 || each != ']' {
                return without_class;
            }
            return (rest[..idx].trim(), rest[idx + 1..].trim());
        }
        count += if each.is_ascii() { 1 } else { 2 };
    }

    without_class
}

impl ArticleSummaryWithRegex {
    /// no n_comments in bbs.ArticleSummary from backend.
    pub fn new(a_b: &bbs::ArticleSummary, update_nano_ts: NanoTS, is_bottom: bool) -> Self {
        let title = big5_to_utf8(&a_b.real_title);
        ArticleSummaryWithRegex {
            bboard_id: a_b.bboard_id.clone(),
            article_id: a_b.article_id.clone(),
            board_article_id: to_board_article_id(&a_b.bboard_id, &a_b.article_id),

            is_deleted: a_b.is_deleted,
            create_time: time4_to_nano_ts(a_b.create_time),
            mtime: time4_to_nano_ts(a_b.mtime),
            recommend: a_b.recommend.into(),
            owner: a_b.owner.clone(),
            full_title: big5_to_utf8(&a_b.full_title),
            title_regex: article_title_to_title_regex(&title),
            title,
            money: a_b.money as isize,
            class: big5_to_utf8(&a_b.class),
            filemode: a_b.filemode,

            update_nano_ts,

            idx: a_b.idx.clone(),

            subject_type: a_b.subject_type,

            is_bottom,
            ..Default::default()
        }
    }
}

/// Every part of the title with 1 to `TITLE_REGEX_N_GRAM` characters. A search for a keyword is an
/// exact match with one of them, which an index can serve.
pub(super) fn article_title_to_title_regex(title: &str) -> Slice<String> {
    let title_chars: Vec<char> = title.chars().collect();
    let n_gram = (title_chars.len()).min(TITLE_REGEX_N_GRAM as usize);
    article_title_to_title_regex_core(&title_chars, n_gram).into()
}

pub(super) fn article_title_to_title_regex_core(title: &[char], n_gram: usize) -> Vec<String> {
    (1..=n_gram)
        .flat_map(|len| title.windows(len))
        .map(|part| part.iter().collect())
        .collect()
}

pub async fn update_article_summary_with_regexes(
    article_summary_with_regexes: &[ArticleSummaryWithRegex],
    update_nano_ts: NanoTS,
) -> Result<()> {
    if article_summary_with_regexes.is_empty() {
        return Ok(());
    }

    let article_c = ARTICLE_C.get();
    let existing = create_missing(&article_c, article_summary_with_regexes, |each| {
        ArticleCreateQuery {
            bboard_id: each.bboard_id.clone(),
            article_id: each.article_id.clone(),
            board_article_id: to_board_article_id(&each.bboard_id, &each.article_id),
            ..Default::default()
        }
    })
    .await?;
    if existing.is_empty() {
        return Ok(());
    }

    let updates: Vec<UpdatePair> = existing
        .into_iter()
        .map(|each| {
            let filter = article_not_deleted(&each.bboard_id, &each.article_id);
            let filter = updated_before(&filter, ARTICLE_UPDATE_NANO_TS_B, update_nano_ts);
            UpdatePair::new(&filter, each)
        })
        .collect();
    article_c.bulk_update_one_only(&updates).await?;
    Ok(())
}

pub async fn get_article_summary_with_regex(
    bboard_id: &BBoardID,
    article_id: &ArticleID,
) -> Result<Option<ArticleSummaryWithRegex>> {
    let query = article_query(bboard_id, article_id);
    let fields = get_fields::<Article, ArticleSummaryWithRegex>();
    none_if_no_documents(ARTICLE_C.get().find_one(&query, Some(&fields)).await)
}
