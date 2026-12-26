use mongodb::bson::Bson;

use super::utils::not_exists;
use super::*;
use crate::db::M;
use crate::gocompat::error::Result;
use crate::gocompat::{Bytes, GoString, Slice};
use crate::pttbbs::bbs::{ArticleID, BBoardID, UUserID};
use crate::pttbbs::ptttype::{FileMode, SubjectType};
use crate::types::{BoardArticleID, ContentID, NanoTS, Rune};
use crate::{bson_m, go_struct};

pub static ARTICLE_C: CollectionSlot = CollectionSlot::new();

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct Article {
        pub version: isize => Version bson: "version";
        pub bboard_id: BBoardID => BBoardID bson: "bid";
        pub article_id: ArticleID => ArticleID bson: "aid";
        pub board_article_id: BoardArticleID => BoardArticleID bson: "baid";

        pub is_deleted: bool => IsDeleted bson: "deleted,omitempty";
        pub filename: String => Filename bson: "filename";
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

        /// used by article-summary
        pub update_nano_ts: NanoTS => UpdateNanoTS bson: "update_nano_ts";

        pub content_mtime: NanoTS => ContentMTime bson: "content_mtime_nano_ts";
        pub content_md5: String => ContentMD5 bson: "content_md5";
        pub content_id: ContentID => ContentID bson: "content_id";
        pub content: Slice<Slice<Option<Rune>>> => Content bson: "content";
        pub content_prefix: Slice<Slice<Option<Rune>>> => ContentPrefix bson: "content_prefix";

        pub ip: GoString => IP bson: "ip";
        /// ip 的中文呈現, 外國則為國家.
        pub host: GoString => Host bson: "host";
        pub bbs: GoString => BBS bson: "bbs";
        pub content_update_nano_ts: NanoTS => ContentUpdateNanoTS bson: "content_update_nano_ts";

        pub signature_dbcs: Bytes => SignatureDBCS bson: "signature_dbcs";
        pub signature_md5: String => SignatureMD5 bson: "signature_md5";

        pub first_comments_md5: String => FirstCommentsMD5 bson: "first_comments_md5";
        pub first_comments_last_time: NanoTS => FirstCommentsLastTime
            bson: "first_comments_last_time_nano_ts";
        pub first_comments_update_nano_ts: NanoTS => FirstCommentsUpdateNanoTS
            bson: "first_comments_update_nano_ts";

        pub n_comments: isize => NComments bson: "n_comments";
        pub comments_update_nano_ts: NanoTS => CommentsUpdateNanoTS
            bson: "comments_update_nano_ts";

        /// 評價
        pub rank: isize => Rank bson: "rank";
        pub rank_to_update_nano_ts: NanoTS => RankToUpdateNanoTS bson: "rank_to_update_nano_ts";
        pub rank_update_nano_ts: NanoTS => RankUpdateNanoTS bson: "rank_update_nano_ts";

        pub subject_type: SubjectType => SubjectType bson: "subject_type";

        pub is_bottom: bool => IsBottom bson: "is_bottom";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct ArticleQuery {
        pub bboard_id: BBoardID => BBoardID bson: "bid";
        pub article_id: ArticleID => ArticleID bson: "aid";
        pub is_deleted: Bson => IsDeleted bson: "deleted,omitempty";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct ArticleCreateQuery {
        pub bboard_id: BBoardID => BBoardID bson: "bid";
        pub article_id: ArticleID => ArticleID bson: "aid";
        pub board_article_id: BoardArticleID => BoardArticleID bson: "baid";

        pub is_deleted: Bson => IsDeleted bson: "deleted,omitempty";
    }
}

pub const ARTICLE_BBOARD_ID_B: &str = "bid";
pub const ARTICLE_ARTICLE_ID_B: &str = "aid";
pub const ARTICLE_BOARD_ARTICLE_ID_B: &str = "baid";

pub const ARTICLE_IS_DELETED_B: &str = "deleted";
pub const ARTICLE_FILENAME_B: &str = "filename";
pub const ARTICLE_CREATE_TIME_B: &str = "create_time_nano_ts";
pub const ARTICLE_MTIME_B: &str = "mtime_nano_ts";
pub const ARTICLE_RECOMMEND_B: &str = "recommend";
pub const ARTICLE_OWNER_B: &str = "owner";
pub const ARTICLE_FULL_TITLE_B: &str = "full_title";
pub const ARTICLE_TITLE_B: &str = "title";
pub const ARTICLE_MONEY_B: &str = "money";
pub const ARTICLE_CLASS_B: &str = "class";
pub const ARTICLE_FILEMODE_B: &str = "mode";
pub const ARTICLE_TITLE_REGEX_B: &str = "title_regex";

pub const ARTICLE_IDX_B: &str = "pttidx";

pub const ARTICLE_UPDATE_NANO_TS_B: &str = "update_nano_ts";

pub const ARTICLE_CONTENT_MTIME_B: &str = "content_mtime_nano_ts";
pub const ARTICLE_CONTENT_MD5_B: &str = "content_md5";
pub const ARTICLE_CONTENT_B: &str = "content";
pub const ARTICLE_CONTENT_PREFIX_B: &str = "content_prefix";

pub const ARTICLE_IP_B: &str = "ip";
pub const ARTICLE_HOST_B: &str = "host";
pub const ARTICLE_BBS_B: &str = "bbs";

pub const ARTICLE_CONTENT_UPDATE_NANO_TS_B: &str = "content_update_nano_ts";

pub const ARTICLE_SIGNATURE_DBCS_B: &str = "signature_dbcs";
pub const ARTICLE_SIGNATURE_MD5_B: &str = "signature_md5";

pub const ARTICLE_FIRST_COMMENTS_MD5_B: &str = "first_comments_md5";
pub const ARTICLE_FIRST_COMMENTS_LAST_TIME_B: &str = "first_comments_last_time_nano_ts";

pub const ARTICLE_FIRST_COMMENTS_UPDATE_NANO_TS_B: &str = "first_comments_update_nano_ts";

pub const ARTICLE_N_COMMENTS_B: &str = "n_comments";
pub const ARTICLE_COMMENTS_UPDATE_NANO_TS_B: &str = "comments_update_nano_ts";

pub const ARTICLE_RANK_B: &str = "rank";
pub const ARTICLE_RANK_TO_UPDATE_NANO_TS_B: &str = "rank_to_update_nano_ts";
pub const ARTICLE_RANK_UPDATE_NANO_TS_B: &str = "rank_update_nano_ts";

pub const ARTICLE_SUBJECT_TYPE_B: &str = "subject_type";

pub const ARTICLE_IS_BOTTOM_B: &str = "is_bottom";

pub(super) fn assert_article_fields() -> Result<()> {
    assert_fields::<Article, ArticleQuery>()?;
    assert_fields::<Article, ArticleContentInfo>()?;
    assert_fields::<Article, ArticleContentMTime>()?;
    assert_fields::<Article, ArticleDetailSummary>()?;
    assert_fields::<Article, ArticleFirstComments>()?;
    assert_fields::<Article, ArticleSummary>()?;
    assert_fields::<Article, ArticleSummaryWithRegex>()?;
    assert_fields::<Article, ArticleNComments>()?;
    assert_fields::<Article, ArticlePermInfo>()
}

pub(super) fn article_query(bboard_id: &BBoardID, article_id: &ArticleID) -> ArticleQuery {
    ArticleQuery {
        bboard_id: bboard_id.clone(),
        article_id: article_id.clone(),
        ..Default::default()
    }
}

/// The filter of the updates that must not touch a deleted article.
pub(super) fn article_not_deleted(bboard_id: &BBoardID, article_id: &ArticleID) -> M {
    bson_m! {
        ARTICLE_BBOARD_ID_B => *bboard_id,
        ARTICLE_ARTICLE_ID_B => *article_id,
        ARTICLE_IS_DELETED_B => not_exists(),
    }
}

pub async fn reset_article_is_bottom(board_id: &BBoardID) -> Result<()> {
    let query = bson_m! {
        ARTICLE_BBOARD_ID_B => *board_id,
        ARTICLE_IS_BOTTOM_B => true,
    };
    let update = bson_m! { "$unset" => bson_m! { ARTICLE_IS_BOTTOM_B => true } };

    let article_c = ARTICLE_C.get();
    article_c.update_many_only_no_set(&query, &update).await?;
    Ok(())
}
