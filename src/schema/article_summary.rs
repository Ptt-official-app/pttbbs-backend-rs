use mongodb::bson::doc;

use super::utils::{create_missing, none_if_no_documents, not_exists, updated_before};
use super::*;
use crate::db::{M, UpdatePair};
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::{self, ArticleID, BBoardID, UUserID};
use crate::pttbbs::ptttype::{FileMode, SubjectType};
use crate::types::{BoardArticleID, NanoTS, big5_to_utf8, time4_to_nano_ts, to_board_article_id};
use crate::{bson_m, go_struct};

go_struct! {
    /// ArticleSummary
    #[derive(Debug, Clone, PartialEq)]
    pub struct ArticleSummary {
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

pub async fn get_article_summary(
    bboard_id: &BBoardID,
    article_id: &ArticleID,
) -> Result<Option<ArticleSummary>> {
    let query = article_query(bboard_id, article_id);
    let fields = get_fields::<Article, ArticleSummary>();
    none_if_no_documents(ARTICLE_C.get().find_one(&query, Some(&fields)).await)
}

pub async fn get_article_summaries_by_board_article_ids(
    board_article_ids: &Slice<BoardArticleID>,
) -> Result<Slice<ArticleSummary>> {
    let query = bson_m! {
        ARTICLE_BOARD_ARTICLE_ID_B => bson_m! { "$in" => *board_article_ids },
    };
    let fields = get_fields::<Article, ArticleSummary>();
    ARTICLE_C.get().find(&query, 0, Some(&fields), None).await
}

pub async fn get_article_summaries_by_owner_id(
    owner_id: &UUserID,
    start_create_time: NanoTS,
    descending: bool,
    limit: isize,
) -> Result<Slice<ArticleSummary>> {
    let mut query = bson_m! {
        ARTICLE_OWNER_B => *owner_id,
        ARTICLE_IS_DELETED_B => not_exists(),
    };
    if start_create_time != NanoTS(0) {
        let the_dir = if descending { "$lte" } else { "$gte" };
        query.set(
            ARTICLE_CREATE_TIME_B,
            &bson_m! { the_dir => start_create_time },
        );
    }
    let sort_opts = doc! { ARTICLE_CREATE_TIME_B: if descending { -1 } else { 1 } };

    let fields = get_fields::<Article, ArticleSummary>();
    let article_c = ARTICLE_C.get();
    article_c
        .find(&query, limit as i64, Some(&fields), Some(sort_opts))
        .await
}

pub async fn get_bottom_article_summaries(board_id: &BBoardID) -> Result<Slice<ArticleSummary>> {
    let query = bson_m! {
        ARTICLE_BBOARD_ID_B => *board_id,
        ARTICLE_IS_BOTTOM_B => true,
        // a deleted article keeps is_bottom, so it must be filtered out explicitly.
        ARTICLE_IS_DELETED_B => not_exists(),
    };
    let sort_opts = doc! { ARTICLE_CREATE_TIME_B: 1, ARTICLE_ARTICLE_ID_B: 1 };

    let fields = get_fields::<Article, ArticleSummary>();
    let article_c = ARTICLE_C.get();
    article_c
        .find(&query, 0, Some(&fields), Some(sort_opts))
        .await
}

pub async fn get_article_summaries(
    board_id: &BBoardID,
    start_idx: &str,
    descending: bool,
    limit: isize,
) -> Result<Slice<ArticleSummary>> {
    let mut query = bson_m! {
        ARTICLE_BBOARD_ID_B => *board_id,
        ARTICLE_IS_DELETED_B => not_exists(),
    };
    if !start_idx.is_empty() {
        let the_dir = if descending { "$lte" } else { "$gte" };
        query.set(ARTICLE_IDX_B, &bson_m! { the_dir => start_idx.to_string() });
    }
    let sort_opts = doc! { ARTICLE_IDX_B: if descending { -1 } else { 1 } };

    let fields = get_fields::<Article, ArticleSummary>();
    let article_c = ARTICLE_C.get();
    article_c
        .find(&query, limit as i64, Some(&fields), Some(sort_opts))
        .await
}

/// Finds the articles whose title contains all the keywords, and returns the next idx too.
///
/// scans at most MAX_ARTICLE_SUMMARIES_BY_REGEX_ROUNDS rounds. If the limit is not reached
/// when the scan stops, the next idx is the idx (inclusive) to continue the scan from.
pub async fn get_article_summaries_by_regex(
    board_id: &BBoardID,
    keyword_list: &[String],
    create_nano_ts: NanoTS,
    article_id: &ArticleID,
    descending: bool,
    limit: isize,
) -> Result<(Slice<ArticleSummary>, String)> {
    let is_to_validate = is_to_validate(keyword_list);
    let (first_pattern, pattern_list) = pattern_list(board_id, keyword_list);

    let order = if descending { -1 } else { 1 };
    let sort_opts = doc! { ARTICLE_CREATE_TIME_B: order, ARTICLE_ARTICLE_ID_B: order };
    let fields = get_fields::<Article, ArticleSummary>();
    let article_c = ARTICLE_C.get();

    let mut next_create_time = create_nano_ts;
    let mut next_article_id = article_id.clone();
    let mut scan_idx = String::new();

    let mut result = Vec::new();
    // One more than the limit tells whether there is another round, and where it starts.
    let n_read = limit.wrapping_add(1);
    let mut is_end_loop = false;
    let mut remaining = limit;
    let mut round = 0;
    while !is_end_loop && remaining > 0 {
        // a title which passes the n-gram regex but not the keyword check is dropped after the db read,
        // so without a cap one request could scan all the articles of the board.
        if round == MAX_ARTICLE_SUMMARIES_BY_REGEX_ROUNDS {
            return Ok((result.into(), scan_idx));
        }

        let query = search_query(
            board_id,
            &first_pattern,
            &pattern_list,
            next_create_time,
            &next_article_id,
            descending,
        );
        let found: Slice<ArticleSummary> = article_c
            .find(
                &query,
                n_read as i64,
                Some(&fields),
                Some(sort_opts.clone()),
            )
            .await?;
        let mut found = found.into_vec();
        if (found.len() as isize) < n_read {
            is_end_loop = true;
        } else {
            let next_article_summary = found[limit as usize].clone();
            found.truncate(limit as usize);

            next_create_time = next_article_summary.create_time;
            next_article_id = next_article_summary.article_id;
            scan_idx = next_article_summary.idx;
        }

        if is_to_validate {
            found.retain(|each| is_valid_title(&each.title, keyword_list));
        }
        found.truncate(remaining as usize);

        remaining -= found.len() as isize;
        result.extend(found);
        round += 1;
    }

    Ok((result.into(), String::new()))
}

/// `getArticleSummariesByRegexSetQuery`
pub(super) fn search_query(
    board_id: &BBoardID,
    first_pattern: &str,
    pattern_list: &[M],
    create_nano_ts: NanoTS,
    article_id: &ArticleID,
    descending: bool,
) -> M {
    let has_words = bson_m! {
        ARTICLE_BBOARD_ID_B => *board_id,
        ARTICLE_TITLE_REGEX_B => first_pattern.to_string(),
        ARTICLE_IS_DELETED_B => not_exists(),
    };
    let and_patterns = |first: M| {
        let conditions: Slice<M> = [first]
            .into_iter()
            .chain(pattern_list.iter().cloned())
            .collect();
        bson_m! { "$and" => conditions }
    };
    if create_nano_ts == NanoTS(0) {
        return and_patterns(has_words);
    }

    let (after, from) = if descending {
        ("$lt", "$lte")
    } else {
        ("$gt", "$gte")
    };
    let at_other_time = has_words
        .clone()
        .with(ARTICLE_CREATE_TIME_B, &bson_m! { after => create_nano_ts });
    let at_same_time = has_words
        .with(ARTICLE_CREATE_TIME_B, &create_nano_ts)
        .with(ARTICLE_ARTICLE_ID_B, &bson_m! { from => *article_id });
    let either: Slice<M> = [at_other_time, at_same_time]
        .map(and_patterns)
        .into_iter()
        .collect();
    bson_m! { "$or" => either }
}

/// `getArticleSummariesByRegexIsToValidate`: `title_regex` only has the parts of a title up to
/// `TITLE_REGEX_N_GRAM` characters, so it cannot tell whether a longer keyword is in the title.
pub(super) fn is_to_validate(keyword_list: &[String]) -> bool {
    keyword_list.iter().any(|each| is_longer_than_n_gram(each))
}

fn is_longer_than_n_gram(keyword: &str) -> bool {
    keyword.chars().count() as isize > TITLE_REGEX_N_GRAM
}

/// `getArticleSummariesByRegexPatternList`
pub(super) fn pattern_list(board_id: &BBoardID, keyword_list: &[String]) -> (String, Slice<M>) {
    let pattern = |keyword: &String| -> String {
        let chars = keyword.chars().take(TITLE_REGEX_N_GRAM as usize);
        chars.collect()
    };
    let Some((first, others)) = keyword_list.split_first() else {
        return (String::new(), Slice::nil());
    };
    let others = others.iter().map(|each| {
        bson_m! {
            ARTICLE_BBOARD_ID_B => *board_id,
            ARTICLE_TITLE_REGEX_B => pattern(each),
        }
    });
    (pattern(first), others.collect())
}

/// `getArticleSummariesByRegexIsValidTitle`
pub(super) fn is_valid_title(title: &str, keyword_list: &[String]) -> bool {
    keyword_list
        .iter()
        .filter(|each| is_longer_than_n_gram(each))
        .all(|each| title.contains(each.as_str()))
}

impl ArticleSummary {
    /// no n_comments in bbs.ArticleSummary from backend.
    pub fn new(a_b: &bbs::ArticleSummary, update_nano_ts: NanoTS) -> Self {
        ArticleSummary {
            bboard_id: a_b.bboard_id.clone(),
            article_id: a_b.article_id.clone(),
            board_article_id: to_board_article_id(&a_b.bboard_id, &a_b.article_id),

            is_deleted: a_b.is_deleted,
            create_time: time4_to_nano_ts(a_b.create_time),
            mtime: time4_to_nano_ts(a_b.mtime),
            recommend: a_b.recommend.into(),
            owner: a_b.owner.clone(),
            full_title: big5_to_utf8(&a_b.full_title),
            title: big5_to_utf8(&a_b.real_title),
            money: a_b.money as isize,
            class: big5_to_utf8(&a_b.class),
            filemode: a_b.filemode,

            update_nano_ts,

            idx: a_b.idx.clone(),

            subject_type: a_b.subject_type,
            ..Default::default()
        }
    }
}

pub async fn update_article_summaries(
    article_summaries: &[ArticleSummary],
    update_nano_ts: NanoTS,
) -> Result<()> {
    if article_summaries.is_empty() {
        return Ok(());
    }

    let article_c = ARTICLE_C.get();
    let existing = create_missing(&article_c, article_summaries, |each| {
        article_query(&each.bboard_id, &each.article_id)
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
