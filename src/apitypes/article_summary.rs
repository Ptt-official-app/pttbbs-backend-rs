use super::*;
use crate::go_struct;
use crate::pttbbs::bbs::{ArticleID, UUserID};
use crate::pttbbs::ptttype::{FileMode, SubjectType};
use crate::schema;
use crate::types::{DEV, SERVICE_MODE, Time8};

const DELETED_TITLE: &str = "本文已被刪除";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct ArticleSummary {
        pub fboard_id: FBoardID => FBoardID json:"bid";
        pub article_id: FArticleID => ArticleID json:"aid";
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
        pub filemode: FileMode => Filemode json:"mode";

        pub url: String => URL json:"url";
        pub read: bool => Read json:"read";

        pub idx: String => Idx json:"idx";

        pub rank: isize => Rank json:"rank";

        pub subject_type: SubjectType => SubjectType json:"subject_type";

        pub token_user: UUserID => TokenUser json:"tokenuser";

        pub editable: bool => Editable json:"editable";
        pub deletable: bool => Deletable json:"deletable";
    }
}

pub fn to_ftitle(title: &str) -> String {
    if SERVICE_MODE.get() == DEV {
        return format!("[測試]{title}");
    }
    title.to_string()
}

/// if article is deleted, hide articleId
/// https://github.com/Ptt-official-app/pttbbs-backend/issues/253#issuecomment-971526173
fn shown_id_and_title(
    is_deleted: bool,
    article_id: &ArticleID,
    title: &str,
) -> (FArticleID, String) {
    if is_deleted {
        return (FArticleID::default(), DELETED_TITLE.to_string());
    }
    (to_farticle_id(article_id), to_ftitle(title))
}

/// Both kinds of summaries in the database have the same fields here.
macro_rules! new_article_summary {
    ($a_db:expr, $user_id:expr) => {{
        let a_db = $a_db;
        let fboard_id = to_fboard_id(&a_db.bboard_id);
        let (article_id, title) =
            shown_id_and_title(a_db.is_deleted, &a_db.article_id, &a_db.title);
        ArticleSummary {
            url: to_url(&fboard_id, &article_id),
            fboard_id,
            article_id,
            is_deleted: a_db.is_deleted,
            create_time: a_db.create_time.to_time8(),
            mtime: a_db.mtime.to_time8(),
            recommend: a_db.recommend,
            n_comments: a_db.n_comments,
            owner: a_db.owner.clone(),
            title,
            money: a_db.money,
            filemode: a_db.filemode,
            class: a_db.class.clone(),

            idx: a_db.idx.clone(),

            rank: a_db.rank,

            subject_type: a_db.subject_type,

            token_user: $user_id.clone(),
            ..Default::default()
        }
    }};
}

impl ArticleSummary {
    pub fn new(a_db: &schema::ArticleSummary, user_id: &UUserID) -> Self {
        new_article_summary!(a_db, user_id)
    }

    /// `NewArticleSummaryFromWithRegex`
    pub fn from_with_regex(a_db: &schema::ArticleSummaryWithRegex, user_id: &UUserID) -> Self {
        new_article_summary!(a_db, user_id)
    }
}
