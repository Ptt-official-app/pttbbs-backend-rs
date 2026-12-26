use crate::pttbbs::api::{LoadGeneralArticlesParams, LoadGeneralArticlesResult};
use crate::pttbbs::bbs::{ArticleID, ArticleSummary, BBoardID, UUserID};
use crate::pttbbs::types::Time4;

pub fn load_general_articles(
    _params: Option<&LoadGeneralArticlesParams>,
) -> LoadGeneralArticlesResult {
    LoadGeneralArticlesResult {
        articles: vec![
            Some(ArticleSummary {
                bboard_id: BBoardID::from("10_WhoAmI"),
                article_id: ArticleID::from("1VrooM21"),
                filename: "M.1607937174.A.081".into(),
                create_time: Time4(1_607_937_174),
                mtime: Time4(1_607_937_100),
                recommend: 3,
                owner: UUserID::from("teemo"),
                class: b"\xb0\xdd\xc3D".into(),
                full_title: b"[\xb0\xdd\xc3D]\xa6A\xa8\xd3\xa9O\xa1H\xa1\xe3".into(),
                money: 12,
                idx: "1607937174@1VrooM21".into(),
                real_title: b"\xa6A\xa8\xd3\xa9O\xa1H\xa1\xe3".into(),
                ..Default::default()
            }),
            Some(ArticleSummary {
                bboard_id: BBoardID::from("10_WhoAmI"),
                article_id: ArticleID::from("19bWBI4Z"),
                filename: "M.1234567890.A.123".into(),
                create_time: Time4(1_234_567_890),
                mtime: Time4(1_234_567_889),
                recommend: 8,
                owner: UUserID::from("okcool"),
                class: b"\xb0\xdd\xc3D".into(),
                full_title: b"[\xb0\xdd\xc3D]\xb5M\xab\xe1\xa9O\xa1H\xa1\xe3".into(),
                money: 3,
                idx: "1234567890@19bWBI4Z".into(),
                real_title: b"\xb5M\xab\xe1\xa9O\xa1H\xa1\xe3".into(),
                ..Default::default()
            }),
        ]
        .into(),
        is_newest: true,
        next_idx: "1234560000@19bUG021".into(),
        next_create_time: Time4(1_234_560_000),
        ..Default::default()
    }
}
