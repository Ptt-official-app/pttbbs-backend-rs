use mongodb::bson::doc;

use super::*;
use crate::go_struct;
use crate::gocompat::error::Result;
use crate::gocompat::{GoString, Slice};
use crate::pttbbs::bbs::{ArticleID, BBoardID};
use crate::pttbbs::ptttype::CommentType;
use crate::types::{CommentID, NanoTS};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct CommentMD5 {
        pub bboard_id: BBoardID => BBoardID bson: "bid";
        pub article_id: ArticleID => ArticleID bson: "aid";

        pub comment_id: CommentID => CommentID bson: "cid";
        pub the_type: CommentType => TheType bson: "type";

        pub create_time: NanoTS => CreateTime bson: "create_time_nano_ts";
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

        /// for reply.
        pub edit_nano_ts: NanoTS => EditNanoTS bson: "edit_nano_ts";
    }
}

pub async fn get_all_comment_md5s(
    board_id: &BBoardID,
    article_id: &ArticleID,
) -> Result<Slice<CommentMD5>> {
    let query = comments_not_deleted(board_id, article_id);
    let sort_opts = doc! { COMMENT_SORT_TIME_B: 1, COMMENT_COMMENT_ID_B: 1 };

    let fields = get_fields::<Comment, CommentMD5>();
    let comment_c = COMMENT_C.get();
    comment_c
        .find(&query, 0, Some(&fields), Some(sort_opts))
        .await
}
