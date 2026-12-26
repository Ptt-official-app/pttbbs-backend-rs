use super::utils::none_if_no_documents;
use super::*;
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::{ArticleID, BBoardID, UUserID};
use crate::types::BoardArticleID;
use crate::{bson_m, go_struct};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct ArticlePermInfo {
        pub bboard_id: BBoardID => BBoardID bson: "bid";
        pub article_id: ArticleID => ArticleID bson: "aid";
        pub board_article_id: BoardArticleID => BoardArticleID bson: "baid";

        pub owner: UUserID => Owner bson: "owner";

        pub is_deleted: bool => IsDeleted bson: "deleted,omitempty";
    }
}

pub async fn get_article_perm_info(
    board_id: &BBoardID,
    article_id: &ArticleID,
) -> Result<Option<ArticlePermInfo>> {
    let query = bson_m! {
        ARTICLE_BBOARD_ID_B => *board_id,
        ARTICLE_ARTICLE_ID_B => *article_id,
    };
    let fields = get_fields::<Article, ArticlePermInfo>();
    none_if_no_documents(ARTICLE_C.get().find_one(&query, Some(&fields)).await)
}

pub async fn get_articles_perm_info(
    board_id: &BBoardID,
    article_ids: &Slice<ArticleID>,
) -> Result<Slice<ArticlePermInfo>> {
    let query = bson_m! {
        ARTICLE_BBOARD_ID_B => *board_id,
        ARTICLE_ARTICLE_ID_B => bson_m! { "$in" => *article_ids },
    };
    let fields = get_fields::<Article, ArticlePermInfo>();
    ARTICLE_C.get().find(&query, 0, Some(&fields), None).await
}
