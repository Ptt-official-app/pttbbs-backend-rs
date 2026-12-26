use super::*;
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::gocompat::strconv::atoi;
use crate::pttbbs::bbs::{ArticleID, BBoardID, UUserID};
use crate::pttbbs::ptttype::CommentType;
use crate::schema;
use crate::types::{CommentID, ContentID, ReadStatus, Rune, Time8};
use crate::{go_newtype, go_string_type, go_struct};

go_newtype! {
    #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct ArticleCommentType(pub String);

    #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct ArticleCommentIdx(pub String);
}
go_string_type!(ArticleCommentType, ArticleCommentIdx);

pub const ARTICLE_COMMENT_TYPE_ARTICLE: &str = "a";
pub const ARTICLE_COMMENT_TYPE_COMMENT: &str = "c";

go_struct! {
    /// An article, or one of its comments together with the article.
    #[derive(Debug, Clone, PartialEq)]
    pub struct ArticleComment {
        pub fboard_id: FBoardID => FBoardID json:"bid";
        pub farticle_id: FArticleID => FArticleID json:"aid";
        pub is_deleted: bool => IsDeleted json:"deleted";
        pub create_time: Time8 => CreateTime json:"create_time";
        pub mtime: Time8 => MTime json:"modified";
        pub recommend: isize => Recommend json:"recommend";
        pub n_comments: isize => NComments json:"n_comments";
        pub owner: UUserID => Owner json:"owner";
        pub title: String => Title json:"title";
        pub money: isize => Money json:"money";
        /// can be: R: 轉, \[class\]
        pub class: String => Class json:"class";

        pub url: String => URL json:"url";
        pub read: ReadStatus => Read json:"read";

        pub idx: String => Idx json:"idx";

        pub rank: isize => Rank json:"rank";

        pub the_type: ArticleCommentType => TheType json:"type";

        pub comment_id: CommentID => CommentID json:"cid,omitempty";
        pub comment_type: CommentType => CommentType json:"ctype,omitzero";
        pub comment_create_time: Time8 => CommentCreateTime json:"ctime,omitzero";
        pub comment: Slice<Slice<Option<Rune>>> => Comment json:"comment,omitempty";

        pub token_user: UUserID => TokenUser json:"tokenuser";
    }
}

impl ArticleComment {
    /// `NewArticleCommentFromArticle`
    pub fn from_article(a_db: &schema::ArticleSummary) -> Self {
        ArticleComment {
            is_deleted: a_db.is_deleted,
            idx: serialize_article_comment_idx(ARTICLE_COMMENT_TYPE_ARTICLE, &a_db.idx),
            the_type: ARTICLE_COMMENT_TYPE_ARTICLE.into(),
            ..Self::of_article(a_db, &a_db.bboard_id, &a_db.article_id)
        }
    }

    /// `NewArticleCommentFromComment`
    pub fn from_comment(a_db: &schema::ArticleSummary, c_db: &schema::CommentSummary) -> Self {
        let comment_idx = serialize_comment_idx(c_db.sort_time, &c_db.comment_id);
        ArticleComment {
            is_deleted: c_db.is_deleted,
            idx: serialize_article_comment_idx(ARTICLE_COMMENT_TYPE_COMMENT, &comment_idx),
            the_type: ARTICLE_COMMENT_TYPE_COMMENT.into(),

            comment_id: c_db.comment_id.clone(),
            comment_type: c_db.the_type,
            comment_create_time: c_db.create_time.to_time8(),
            comment: c_db.content.clone(),
            ..Self::of_article(a_db, &c_db.bboard_id, &c_db.article_id)
        }
    }

    /// The fields that both kinds take from the article.
    fn of_article(
        a_db: &schema::ArticleSummary,
        bboard_id: &BBoardID,
        article_id: &ArticleID,
    ) -> Self {
        let fboard_id = to_fboard_id(bboard_id);
        let farticle_id = to_farticle_id(article_id);
        ArticleComment {
            url: to_url(&fboard_id, &farticle_id),
            fboard_id,
            farticle_id,
            create_time: a_db.create_time.to_time8(),
            mtime: a_db.mtime.to_time8(),
            recommend: a_db.recommend,
            n_comments: a_db.n_comments,
            owner: a_db.owner.clone(),
            title: a_db.title.clone(),
            money: a_db.money,
            class: a_db.class.clone(),
            rank: a_db.rank,
            ..Default::default()
        }
    }
}

pub fn serialize_article_comment_idx(the_type: &str, idx: &str) -> String {
    if idx.is_empty() {
        return String::new();
    }
    format!("{the_type}#{idx}")
}

/// Err: `ERR_INVALID_IDX`
pub fn deserialize_article_comment_idx(the_idx: &str) -> Result<(ArticleCommentType, String)> {
    let (the_type, sub_idx) = the_idx.split_once('#').ok_or(ERR_INVALID_IDX)?;
    Ok((the_type.into(), sub_idx.to_string()))
}

pub fn serialize_content_idx(content_id: &ContentID, content_idx: isize) -> String {
    format!("{content_id}^{content_idx}")
}

/// Err: `ERR_INVALID_IDX`
pub fn deserialize_content_idx(the_idx: &str) -> Result<(ContentID, isize)> {
    let parts: Vec<&str> = the_idx.split('^').collect();
    let [content_id, content_idx] = parts[..] else {
        return Err(ERR_INVALID_IDX);
    };
    let content_idx = atoi(content_idx).map_err(|_| ERR_INVALID_IDX)?;
    Ok((content_id.into(), content_idx))
}
