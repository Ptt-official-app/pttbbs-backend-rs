use crate::pttbbs::api::CreateArticleParams;
use crate::pttbbs::bbs::{ArticleID, ArticleSummary, BBoardID, UUserID};
use crate::pttbbs::types::Time4;

pub fn create_article(_params: &CreateArticleParams) -> ArticleSummary {
    ArticleSummary {
        bboard_id: BBoardID::from("10_WhoAmI"),
        article_id: ArticleID::from("1VrooM22"),
        filename: "M.1607937174.A.082".into(),
        create_time: Time4(1_607_937_174),
        mtime: Time4(1_607_937_100),
        owner: UUserID::from("SYSOP"),
        class: b"\xb4\xfa\xb8\xd5".into(),
        full_title: b"[\xb4\xfa\xb8\xd5]this is a test".into(),
        real_title: b"this is a test".into(),
        ..Default::default()
    }
}
