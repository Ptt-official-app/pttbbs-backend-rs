use super::*;
use crate::go_struct;
use crate::pttbbs::bbs::UUserID;
use crate::schema;
use crate::types::Time8;

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct ManArticleSummary {
        pub fboard_id: FBoardID => FBoardID json:"bid";
        pub article_id: FArticleID => ArticleID json:"aid";
        pub level_idx: FArticleID => LevelIdx json:"level_idx";
        pub create_time: Time8 => CreateTime json:"create_time";
        pub mtime: Time8 => MTime json:"modified";

        pub title: String => Title json:"title";

        pub is_dir: bool => IsDir json:"is_dir";

        pub token_user: UUserID => TokenUser json:"tokenuser";
    }
}

impl ManArticleSummary {
    pub fn new(article_summary_db: &schema::ManArticleSummary, user_id: &UUserID) -> Self {
        ManArticleSummary {
            fboard_id: to_fboard_id(&article_summary_db.bboard_id),
            article_id: to_farticle_id_from_man_article_id(&article_summary_db.article_id),

            level_idx: to_farticle_id_from_man_article_id(&article_summary_db.level_idx),

            create_time: article_summary_db.create_time.to_time8(),
            mtime: article_summary_db.mtime.to_time8(),

            title: article_summary_db.title.clone(),
            is_dir: article_summary_db.is_dir,

            token_user: user_id.clone(),
        }
    }
}
