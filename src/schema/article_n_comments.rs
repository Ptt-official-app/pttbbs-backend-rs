use super::*;
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::{ArticleID, BBoardID};
use crate::{bson_m, go_struct};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct ArticleNComments {
        pub bboard_id: BBoardID => BBoardID bson: "bid";
        pub article_id: ArticleID => ArticleID bson: "aid";

        /// n_comments is read-only in article-summary.
        pub n_comments: isize => NComments bson: "n_comments,omitempty";

        /// 評價
        pub rank: isize => Rank bson: "rank,omitempty";
    }
}

pub async fn get_article_n_comments_by_article_ids(
    bboard_id: &BBoardID,
    article_ids: &Slice<ArticleID>,
) -> Result<Slice<ArticleNComments>> {
    let query = bson_m! {
        ARTICLE_BBOARD_ID_B => *bboard_id,
        ARTICLE_ARTICLE_ID_B => bson_m! { "$in" => *article_ids },
    };
    let fields = get_fields::<Article, ArticleNComments>();
    ARTICLE_C.get().find(&query, 0, Some(&fields), None).await
}
