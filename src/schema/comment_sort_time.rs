use super::*;
use crate::go_struct;
use crate::gocompat::error::Result;
use crate::gocompat::{Map, Slice};
use crate::pttbbs::bbs::{ArticleID, BBoardID};
use crate::types::{CommentID, NanoTS};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct CommentSortTime {
        pub comment_id: CommentID => CommentID bson: "cid";
        pub sort_time: NanoTS => SortTime bson: "sort_time_nano_ts";
    }
}

pub async fn get_comment_sort_time_map_by_comment_ids(
    board_id: &BBoardID,
    article_id: &ArticleID,
    comment_ids: &Slice<CommentID>,
) -> Result<Map<CommentID, NanoTS>> {
    let query = comments_with_ids(board_id, article_id, comment_ids);
    let fields = get_fields::<Comment, CommentSortTime>();
    let comment_c = COMMENT_C.get();
    let comment_sort_times: Slice<CommentSortTime> =
        comment_c.find(&query, 0, Some(&fields), None).await?;
    Ok(comment_sort_times
        .into_iter()
        .map(|each| (each.comment_id, each.sort_time))
        .collect())
}
