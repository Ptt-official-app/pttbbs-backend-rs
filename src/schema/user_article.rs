use super::*;
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::{ArticleID, BBoardID, UUserID};
use crate::types::{BoardArticleID, NanoTS};
use crate::{bson_m, go_struct};

pub static USER_ARTICLE_C: CollectionSlot = CollectionSlot::new();

go_struct! {
    /// user-文章
    #[derive(Debug, Clone, PartialEq)]
    pub struct UserArticle {
        pub user_id: UUserID => UserID bson: "user_id";
        pub board_id: BBoardID => BoardID bson: "bid";
        pub article_id: ArticleID => ArticleID bson: "aid";
        pub board_article_id: BoardArticleID => BoardArticleID bson: "baid";
        pub read_update_nano_ts: NanoTS => ReadUpdateNanoTS bson: "update_nano_ts";

        /// 不看這篇文章
        pub article_blocked: bool => ArticleBlocked bson: "article_blocked";
        pub article_blocked_reason: String => ArticleBlockedReason bson: "article_blocked_reason";
        pub article_blocked_update_nano_ts: NanoTS => ArticleBlockedUpdateNanoTS
            bson: "article_blocked_update_nano_ts";

        /// 檢舉這篇文章
        pub article_reported: bool => ArticleReported bson: "article_reported";
        pub article_reported_reason: String => ArticleReportedReason
            bson: "article_reported_reason";
        pub article_reported_update_nano_ts: NanoTS => ArticleReportedUpdateNanoTS
            bson: "article_reported_update_nano_ts";
    }
}

pub const USER_ARTICLE_USER_ID_B: &str = "user_id";
pub const USER_ARTICLE_BOARD_ID_B: &str = "bid";
pub const USER_ARTICLE_ARTICLE_ID_B: &str = "aid";
pub const USER_ARTICLE_BOARD_ARTICLE_ID_B: &str = "baid";
pub const USER_ARTICLE_READ_UPDATE_NANO_TS_B: &str = "update_nano_ts";

pub const USER_ARTICLE_ARTICLE_BLOCKED_B: &str = "article_blocked";
pub const USER_ARTICLE_ARTICLE_BLOCKED_REASON_B: &str = "article_blocked_reason";
pub const USER_ARTICLE_ARTICLE_BLOCKED_UPDATE_NANO_TS_B: &str = "article_blocked_update_nano_ts";

pub const USER_ARTICLE_ARTICLE_REPORTED_B: &str = "article_reported";
pub const USER_ARTICLE_ARTICLE_REPORTED_REASON_B: &str = "article_reported_reason";
pub const USER_ARTICLE_ARTICLE_REPORTED_UPDATE_NANO_TS_B: &str = "article_reported_update_nano_ts";

pub(super) fn assert_user_article_fields() -> Result<()> {
    assert_fields::<UserArticle, UserReadArticle>()?;
    assert_fields::<UserArticle, UserReadArticleQuery>()
}

/// Reads the collection of `USER_BOARD_C`, as Go does.
pub async fn find_user_articles(
    user_id: &UUserID,
    board_id: &BBoardID,
    article_ids: &Slice<ArticleID>,
) -> Result<Slice<UserArticle>> {
    let query = bson_m! {
        USER_ARTICLE_USER_ID_B => *user_id,
        USER_ARTICLE_BOARD_ID_B => *board_id,
        USER_ARTICLE_ARTICLE_ID_B => bson_m! { "$in" => *article_ids },
    };
    USER_BOARD_C.get().find(&query, 0, None, None).await
}
