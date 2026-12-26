use super::load_general_articles;
use crate::pttbbs::api::{LoadGeneralArticlesParams, LoadGeneralArticlesResult};
use crate::pttbbs::bbs::{ArticleID, ArticleSummary, BBoardID, UUserID};
use crate::pttbbs::types::Time4;

pub fn load_general_articles2(params: &LoadGeneralArticlesParams) -> LoadGeneralArticlesResult {
    if params.start_idx.is_empty() {
        return load_general_articles(Some(params));
    }

    let article_summary = match params.start_idx.as_str() {
        "1607937174@1VrooM21" => Some(ArticleSummary {
            bboard_id: BBoardID::from("10_WhoAmI"),
            article_id: ArticleID::from("1VrooM21"),
            filename: "M.1607937174.A.081".into(),
            create_time: Time4(1_607_937_174),
            mtime: Time4(1_607_937_100),
            recommend: 3,
            owner: UUserID::from("SYSOP"),
            class: b"\xb0\xdd\xc3D".into(),
            full_title: b"[\xb0\xdd\xc3D]\xa6A\xa8\xd3\xa9O\xa1H\xa1\xe3".into(),
            money: 12,
            idx: "1607937174@1VrooM21".into(),
            real_title: b"\xa6A\xa8\xd3\xa9O\xa1H\xa1\xe3".into(),
            ..Default::default()
        }),
        "1608386280@1VtWRel9" => Some(ArticleSummary {
            bboard_id: BBoardID::from("10_WhoAmI"),
            article_id: ArticleID::from("1VtWRel9"),
            filename: "M.1608386280.A.BC9".into(),
            create_time: Time4(1_608_386_280),
            mtime: Time4(1_608_386_280),
            recommend: 8,
            owner: UUserID::from("SYSOP"),
            class: b"\xb0\xdd\xc3D".into(),
            full_title: b"[\xb0\xdd\xc3D]\xb5M\xab\xe1\xa9O\xa1H\xa1\xe3".into(),
            money: 3,
            idx: "1608386280@1VtWRel9".into(),
            real_title: b"\xb5M\xab\xe1\xa9O\xa1H\xa1\xe3".into(),
            ..Default::default()
        }),
        "1607202240@1Vo_N0CD" => Some(ArticleSummary {
            bboard_id: BBoardID::from("10_WhoAmI"),
            article_id: ArticleID::from("1Vo_N0CD"),
            filename: "M.1607202240.A.30D".into(),
            create_time: Time4(1_608_386_280),
            mtime: Time4(1_608_386_280),
            recommend: 8,
            owner: UUserID::from("SYSOP"),
            class: b"\xb0\xdd\xc3D".into(),
            full_title: b"[\xb0\xdd\xc3D]\xb5M\xab\xe1\xa9O\xa1H\xa1\xe3".into(),
            money: 3,
            idx: "11607202240@1Vo_N0CD".into(),
            real_title: b"\xb5M\xab\xe1\xa9O\xa1H\xa1\xe3".into(),
            ..Default::default()
        }),
        "1234560000@19bUG021" => Some(ArticleSummary {
            bboard_id: BBoardID::from("10_WhoAmI"),
            article_id: ArticleID::from("19bUG021"),
            filename: "M.1234560000.A.081".into(),
            create_time: Time4(1_234_560_000),
            mtime: Time4(1_234_560_000),
            recommend: 13,
            owner: UUserID::from("SYSOP"),
            class: b"\xb0\xdd\xc3D".into(),
            full_title: b"[\xb0\xdd\xc3D]\xb3o\xacO SYSOP".into(),
            idx: "1234560000@19bUG021".into(),
            real_title: b"\xb3o\xacO SYSOP".into(),
            ..Default::default()
        }),

        _ => None,
    };
    // The oldest article is the last page, so callers that follow next_idx terminate.
    let next_idx = if params.start_idx == "1234560000@19bUG021" {
        ""
    } else {
        "1234560000@19bUG021"
    };

    LoadGeneralArticlesResult {
        articles: vec![article_summary].into(),
        is_newest: true,
        next_idx: next_idx.into(),
        next_create_time: Time4(1_234_560_000),
        ..Default::default()
    }
}
