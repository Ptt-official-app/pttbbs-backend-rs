use mongodb::bson::doc;

use super::utils::{create_missing, not_exists, set_and_unset, updated_before};
use super::*;
use crate::db::{M, UpdatePair};
use crate::gocompat::error::Result;
use crate::gocompat::{Bytes, GoString, Map, Slice};
use crate::pttbbs::bbs::{ArticleID, BBoardID};
use crate::pttbbs::ptttype::{COMMENT_TYPE_REPLY, CommentType};
use crate::types::{CommentID, NanoTS, Rune, is_reply_id, to_comment_id};
use crate::{bson_m, go_struct};

pub static COMMENT_C: CollectionSlot = CollectionSlot::new();

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct Comment {
        pub bboard_id: BBoardID => BBoardID bson: "bid";
        pub article_id: ArticleID => ArticleID bson: "aid";

        /// XXX currently it's very hard to maintain the comment-id.
        /// if we do comment-id only based on MD5:
        ///   got duplicated md5-id if the owner posts the same comments
        ///   within 1 min.
        ///
        /// if we add the inferred CreateTime into the comment-id:
        ///   the CreateTime may be changed if the author deletes
        ///   some other comments within same minute.
        pub comment_id: CommentID => CommentID bson: "cid";
        pub the_type: CommentType => TheType bson: "type";
        pub ref_ids: Slice<CommentID> => RefIDs bson: "refids";
        pub is_deleted: bool => IsDeleted bson: "deleted,omitempty";
        pub delete_reason: String => DeleteReason bson: "delete_reason,omitempty";
        pub create_time: NanoTS => CreateTime bson: "create_time_nano_ts";
        /// Cut out of the bytes of the comment, so it can be something else than a user id.
        pub owner: GoString => Owner bson: "owner";
        /// content in comment is colorless.
        pub content: Slice<Slice<Option<Rune>>> => Content bson: "content";
        pub ip: GoString => IP bson: "ip";
        /// ip 的中文呈現, 外國則為國家.
        pub host: GoString => Host bson: "host";
        pub md5: String => MD5 bson: "md5";

        /// create-time from first-comments.
        pub first_create_time: NanoTS => FirstCreateTime
            bson: "first_create_time_nano_ts,omitempty";
        /// create-time from inferred.
        pub inferred_create_time: NanoTS => InferredCreateTime
            bson: "inferred_create_time_nano_ts,omitempty";
        /// create-time from new comment.
        pub new_create_time: NanoTS => NewCreateTime bson: "new_create_time_nano_ts,omitempty";

        pub sort_time: NanoTS => SortTime bson: "sort_time_nano_ts";

        pub the_date: GoString => TheDate bson: "the_date";
        pub dbcs: Bytes => DBCS json: "-" bson: "dbcs";
        pub dbcs_str: GoString => DBCSStr json: "-" bson: "dbcsstr";

        /// for reply.
        pub edit_nano_ts: NanoTS => EditNanoTS bson: "edit_nano_ts";

        pub update_nano_ts: NanoTS => UpdateNanoTS bson: "update_nano_ts";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct CommentQuery {
        pub bboard_id: BBoardID => BBoardID bson: "bid";
        pub article_id: ArticleID => ArticleID bson: "aid";
        pub comment_id: CommentID => CommentID bson: "cid";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct CommentArticleQuery {
        pub bboard_id: BBoardID => BBoardID bson: "bid";
        pub article_id: ArticleID => ArticleID bson: "aid";
    }
}

pub const COMMENT_BBOARD_ID_B: &str = "bid";
pub const COMMENT_ARTICLE_ID_B: &str = "aid";
pub const COMMENT_COMMENT_ID_B: &str = "cid";
pub const COMMENT_THE_TYPE_B: &str = "type";
pub const COMMENT_REF_IDS_B: &str = "refids";
pub const COMMENT_IS_DELETED_B: &str = "deleted";
pub const COMMENT_DELETE_REASON_B: &str = "delete_reason";
pub const COMMENT_CREATE_TIME_B: &str = "create_time_nano_ts";
pub const COMMENT_OWNER_B: &str = "owner";
pub const COMMENT_CONTENT_B: &str = "content";
pub const COMMENT_IP_B: &str = "ip";
pub const COMMENT_HOST_B: &str = "host";
pub const COMMENT_MD5_B: &str = "md5";

pub const COMMENT_FIRST_CREATE_TIME_B: &str = "first_create_time_nano_ts";
pub const COMMENT_INFERRED_CREATE_TIME_B: &str = "inferred_create_time_nano_ts";
pub const COMMENT_NEW_CREATE_TIME_B: &str = "new_create_time_nano_ts";

pub const COMMENT_SORT_TIME_B: &str = "sort_time_nano_ts";

pub const COMMENT_THE_DATE_B: &str = "the_date";
pub const COMMENT_DBCS_B: &str = "dbcs";

pub const COMMENT_EDIT_NANO_TS_B: &str = "edit_nano_ts";

pub const COMMENT_UPDATE_NANO_TS_B: &str = "update_nano_ts";

pub(super) fn assert_comment_fields() -> Result<()> {
    assert_fields::<Comment, CommentQuery>()?;
    assert_fields::<Comment, CommentArticleQuery>()?;
    assert_fields::<Comment, CommentSummary>()?;
    assert_fields::<Comment, CommentIsDeleted>()?;
    assert_fields::<Comment, CommentMD5>()?;
    assert_fields::<Comment, CommentDBCS>()?;
    assert_fields::<Comment, CommentSortTime>()
}

/// The filter of the comments of an article that are not deleted.
pub(super) fn comments_not_deleted(board_id: &BBoardID, article_id: &ArticleID) -> M {
    bson_m! {
        COMMENT_BBOARD_ID_B => *board_id,
        COMMENT_ARTICLE_ID_B => *article_id,
        COMMENT_IS_DELETED_B => not_exists(),
    }
}

/// The filter of the comments with the ids. Mongo reports an error if the ids are nil.
pub(super) fn comments_with_ids(
    board_id: &BBoardID,
    article_id: &ArticleID,
    comment_ids: &Slice<CommentID>,
) -> M {
    bson_m! {
        COMMENT_BBOARD_ID_B => *board_id,
        COMMENT_ARTICLE_ID_B => *article_id,
        COMMENT_COMMENT_ID_B => bson_m! { "$in" => *comment_ids },
    }
}

pub async fn get_comment_map_by_comment_ids(
    board_id: &BBoardID,
    article_id: &ArticleID,
    comment_ids: &Slice<CommentID>,
) -> Result<Map<CommentID, Comment>> {
    let query = comments_with_ids(board_id, article_id, comment_ids);
    let comments: Slice<Comment> = COMMENT_C.get().find(&query, 0, None, None).await?;
    Ok(comments
        .into_iter()
        .map(|each| (each.comment_id.clone(), each))
        .collect())
}

/// `_comment_id` has no effect.
pub async fn get_comments(
    board_id: &BBoardID,
    article_id: &ArticleID,
    sort_nano_ts: NanoTS,
    _comment_id: &CommentID,
    descending: bool,
    limit: isize,
) -> Result<Slice<Comment>> {
    let mut query = comments_not_deleted(board_id, article_id);
    if sort_nano_ts != NanoTS(0) {
        let the_dir = if descending { "$lte" } else { "$gte" };
        query.set(COMMENT_SORT_TIME_B, &bson_m! { the_dir => sort_nano_ts });
    }
    let sort_opts = doc! { COMMENT_SORT_TIME_B: if descending { -1 } else { 1 } };

    let comment_c = COMMENT_C.get();
    comment_c
        .find(&query, limit as i64, None, Some(sort_opts))
        .await
}

pub async fn count_comments(board_id: &BBoardID, article_id: &ArticleID) -> Result<isize> {
    let query = comments_not_deleted(board_id, article_id);
    let count = COMMENT_C.get().count(&query, 0).await?;
    Ok(count as isize)
}

/// XXX hack in update_comments_core:
///
/// treat all the comments as non-deleted and unset IsDeleted.
pub async fn update_comments(comments: &[Comment], update_nano_ts: NanoTS) -> Result<()> {
    for block in comments.chunks(MAX_COMMENT_BLOCK.get() as usize) {
        update_comments_core(block, update_nano_ts).await?;
    }
    Ok(())
}

async fn update_comments_core(comments: &[Comment], update_nano_ts: NanoTS) -> Result<()> {
    let comment_c = COMMENT_C.get();
    let existing = create_missing(&comment_c, comments, |each| CommentQuery {
        bboard_id: each.bboard_id.clone(),
        article_id: each.article_id.clone(),
        comment_id: each.comment_id.clone(),
    })
    .await?;
    if existing.is_empty() {
        return Ok(());
    }

    let updates: Vec<UpdatePair> = existing
        .into_iter()
        .map(|each| {
            let filter = bson_m! {
                COMMENT_BBOARD_ID_B => each.bboard_id,
                COMMENT_ARTICLE_ID_B => each.article_id,
                COMMENT_COMMENT_ID_B => each.comment_id,
            };
            let filter = updated_before(&filter, COMMENT_UPDATE_NANO_TS_B, update_nano_ts);
            UpdatePair::new(&filter, &set_and_unset(each, &[COMMENT_IS_DELETED_B]))
        })
        .collect();
    comment_c.bulk_update_one_only_no_set(&updates).await?;
    Ok(())
}

/// A nil rune, which Go cannot read either.
fn rune(each: &Option<Rune>) -> &Rune {
    let Some(rune) = each else {
        panic!("invalid memory address or nil pointer dereference: a nil rune");
    };
    rune
}

impl Comment {
    /// Drops the spaces at the end of every line.
    pub fn clean_comment(&mut self) {
        let trimmed: &[u8] = if self.the_type == COMMENT_TYPE_REPLY {
            b"\t\r"
        } else {
            b" \t\r"
        };

        for line in self.content.iter_mut() {
            let Some(last_rune) = line.last_mut() else {
                continue;
            };
            let utf8 = rune(last_rune).utf8.as_bytes();
            let end = utf8.iter().rposition(|c| !trimmed.contains(c));
            let utf8 = utf8[..end.map_or(0, |idx| idx + 1)].into();
            if let Some(last_rune) = last_rune {
                last_rune.utf8 = utf8;
            }
        }
    }

    /// Drops the lines without text at both ends.
    pub fn clean_reply(&mut self) {
        let has_text: Vec<bool> = self
            .content
            .iter()
            .map(|line| line.iter().map(|each| rune(each).utf8.len()).sum::<usize>() != 0)
            .collect();
        let first = has_text.iter().position(|has_text| *has_text);
        let last = has_text.iter().rposition(|has_text| *has_text);
        self.content = match first.zip(last) {
            Some((first, last)) => self.content[first..=last].to_vec().into(),
            None => Slice::nil(),
        };
    }

    pub fn set_sort_time(&mut self, sort_time: NanoTS) {
        self.sort_time = sort_time;
        // special treat for reply
        if self.the_type == COMMENT_TYPE_REPLY && is_reply_id(&self.comment_id) {
            return;
        }
        self.comment_id = to_comment_id(sort_time, &self.md5);
    }
}
