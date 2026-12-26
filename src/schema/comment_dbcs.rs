use mongodb::bson::doc;

use super::*;
use crate::go_struct;
use crate::gocompat::error::Result;
use crate::gocompat::{Bytes, Slice};
use crate::pttbbs::bbs::{ArticleID, BBoardID};
use crate::types::{CommentID, NanoTS};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct CommentDBCS {
        pub bboard_id: BBoardID => BBoardID bson: "bid";
        pub article_id: ArticleID => ArticleID bson: "aid";
        pub comment_id: CommentID => CommentID bson: "cid";

        pub sort_time: NanoTS => SortTime bson: "sort_time_nano_ts";
        pub dbcs: Bytes => DBCS bson: "dbcs";
    }
}

pub async fn get_all_comment_dbcss(
    board_id: &BBoardID,
    article_id: &ArticleID,
) -> Result<Slice<CommentDBCS>> {
    let query = comments_not_deleted(board_id, article_id);
    let sort_opts = doc! { COMMENT_SORT_TIME_B: 1, COMMENT_COMMENT_ID_B: 1 };

    let fields = get_fields::<Comment, CommentDBCS>();
    let comment_c = COMMENT_C.get();
    comment_c
        .find(&query, 0, Some(&fields), Some(sort_opts))
        .await
}
