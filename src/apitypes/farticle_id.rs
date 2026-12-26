use crate::pttbbs::bbs::{ArticleID, to_article_id};
use crate::pttbbs::ptttype::Filename_t;
use crate::pttbbs::types::cstr_to_string;
use crate::types::ManArticleID;
use crate::{go_newtype, go_string_type};

go_newtype! {
    /// The id of an article for the frontend: its filename.
    #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct FArticleID(pub String);
}
go_string_type!(FArticleID);

/// Panics on an id shorter than eight bytes, as Go does: it ends as the same status 500.
pub fn to_farticle_id(article_id: &ArticleID) -> FArticleID {
    FArticleID(cstr_to_string(&article_id.to_filename().0).to_text())
}

pub fn to_farticle_id_from_man_article_id(article_id: &ManArticleID) -> FArticleID {
    FArticleID(article_id.0.clone())
}

impl FArticleID {
    pub fn to_article_id(&self) -> ArticleID {
        to_article_id(&Filename_t::new(self.0.as_bytes()))
    }

    pub fn to_man_article_id(&self) -> ManArticleID {
        ManArticleID(self.0.clone())
    }
}
