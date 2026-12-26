use super::*;
use crate::db::M;
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::BBoardID;
use crate::pttbbs::ptttype::FileMode;
use crate::types::{ContentID, ManArticleID, NanoTS, Rune};
use crate::{bson_m, go_struct};

pub static MAN_ARTICLE_C: CollectionSlot = CollectionSlot::new();

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct ManArticle {
        pub version: isize => Version bson: "version";
        pub bboard_id: BBoardID => BBoardID bson: "bid";
        pub article_id: ManArticleID => ArticleID bson: "aid";
        pub level_idx: ManArticleID => LevelIdx bson: "level_idx";
        pub is_deleted: bool => IsDeleted bson: "deleted,omitempty";
        pub create_time: NanoTS => CreateTime bson: "create_time_nano_ts";
        pub mtime: NanoTS => MTime bson: "mtime_nano_ts";

        pub title: String => Title bson: "title";
        pub filemode: FileMode => Filemode bson: "mode";

        pub is_dir: bool => IsDir bson: "is_dir";

        /// used by article-summary
        pub update_nano_ts: NanoTS => UpdateNanoTS bson: "update_nano_ts";

        pub content_mtime: NanoTS => ContentMTime bson: "content_mtime_nano_ts";
        pub content_md5: String => ContentMD5 bson: "content_md5";
        pub content_id: ContentID => ContentID bson: "content_id";
        pub content: Slice<Slice<Option<Rune>>> => Content bson: "content";

        pub content_update_nano_ts: NanoTS => ContentUpdateNanoTS bson: "content_update_nano_ts";

        pub idx: isize => Idx bson: "pttidx";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct ManArticleQuery {
        pub bboard_id: BBoardID => BBoardID bson: "bid";
        pub level_idx: ManArticleID => LevelIdx bson: "level_idx";
        pub idx: isize => Idx bson: "pttidx";
    }
}

pub const MAN_ARTICLE_BBOARD_ID_B: &str = "bid";
pub const MAN_ARTICLE_ARTICLE_ID_B: &str = "aid";
pub const MAN_ARTICLE_LEVEL_IDX_B: &str = "level_idx";
pub const MAN_ARTICLE_IS_DELETED_B: &str = "deleted";
pub const MAN_ARTICLE_CREATE_TIME_B: &str = "create_time_nano_ts";
pub const MAN_ARTICLE_TITLE_B: &str = "title";
pub const MAN_ARTICLE_FILEMODE_B: &str = "mode";
pub const MAN_ARTICLE_IS_DIR_B: &str = "is_dir";

pub const MAN_ARTICLE_UPDATE_NANO_TS_B: &str = "update_nano_ts";
pub const MAN_ARTICLE_CONTENT_MTIME_B: &str = "content_mtime_nano_ts";
pub const MAN_ARTICLE_CONTENT_MD5_B: &str = "content_md5";
pub const MAN_ARTICLE_CONTENT_B: &str = "content";
pub const MAN_ARTICLE_CONTENT_ID_B: &str = "content_id";

/// There is no such field.
pub const MAN_ARTICLE_IP_B: &str = "";
/// There is no such field.
pub const MAN_ARTICLE_HOST_B: &str = "";
/// There is no such field.
pub const MAN_ARTICLE_BBS_B: &str = "";
pub const MAN_ARTICLE_CONTENT_UPDATE_NANO_TS_B: &str = "content_update_nano_ts";

pub const MAN_ARTICLE_IDX_B: &str = "pttidx";

pub(super) fn assert_man_article_fields() -> Result<()> {
    assert_fields::<ManArticle, ManArticleQuery>()?;
    assert_fields::<ManArticle, ManArticleSummary>()?;
    assert_fields::<ManArticle, ManArticleDetailSummary>()?;
    assert_fields::<ManArticle, ManArticleContentInfo>()
}

pub(super) fn man_article_query(bboard_id: &BBoardID, article_id: &ManArticleID) -> M {
    bson_m! {
        MAN_ARTICLE_BBOARD_ID_B => *bboard_id,
        MAN_ARTICLE_ARTICLE_ID_B => *article_id,
    }
}
