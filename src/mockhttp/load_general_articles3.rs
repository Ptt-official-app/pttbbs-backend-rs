use crate::pttbbs::api::{LoadGeneralArticlesParams, LoadGeneralArticlesResult};
use crate::pttbbs::bbs::{ArticleID, ArticleSummary, BBoardID, UUserID};
use crate::pttbbs::types::Time4;

pub fn load_general_articles3(params: &LoadGeneralArticlesParams) -> LoadGeneralArticlesResult {
    if params.start_idx.is_empty() {
        return LoadGeneralArticlesResult {
            articles: vec![
                Some(ArticleSummary {
                    bboard_id: BBoardID::from("1_SYSOP"),
                    article_id: ArticleID::from("1VrooO21"),
                    filename: "M.1607937176.A.081".into(),
                    create_time: Time4(1_607_937_176),
                    mtime: Time4(1_607_937_100),
                    recommend: 10,
                    owner: UUserID::from("teemo"),
                    class: b"\xb0\xdd\xc3D".into(),
                    full_title: b"[\xb0\xdd\xc3D]\xa6A\xa8\xd3\xa9O\xa1H\xa1\xe3".into(),
                    money: 12,
                    idx: "1607937176@1VrooO21".into(),
                    real_title: b"\xa6A\xa8\xd3\xa9O\xa1H\xa1\xe3".into(),
                    ..Default::default()
                }),
                Some(ArticleSummary {
                    bboard_id: BBoardID::from("1_SYSOP"),
                    article_id: ArticleID::from("19bWBK4Z"),
                    filename: "M.1234567892.A.123".into(),
                    create_time: Time4(1_234_567_892),
                    mtime: Time4(1_234_567_889),
                    recommend: 24,
                    owner: UUserID::from("teemo"),
                    class: b"\xb0\xdd\xc3D".into(),
                    full_title: b"[\xb0\xdd\xc3D]\xb5M\xab\xe1\xa9O\xa1H\xa1\xe3".into(),
                    money: 3,
                    idx: "1234567892@19bWBK4Z".into(),
                    real_title: b"\xb5M\xab\xe1\xa9O\xa1H\xa1\xe3".into(),
                    ..Default::default()
                }),
            ]
            .into(),
            is_newest: true,
            next_idx: "1234560000@19bUG021".into(),
            next_create_time: Time4(1_234_560_000),
            ..Default::default()
        };
    }

    let article_summary = match params.start_idx.as_str() {
        "1607937174@1VrooM21" => Some(ArticleSummary {
            bboard_id: BBoardID::from("1_SYSOP"),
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
            bboard_id: BBoardID::from("1_SYSOP"),
            article_id: ArticleID::from("1VtWRel9"),
            filename: "M.1234567890.A.123".into(),
            create_time: Time4(1_608_386_280),
            mtime: Time4(1_608_386_280),
            recommend: 8,
            owner: UUserID::from("SYSOP"),
            class: b"\xb0\xdd\xc3D".into(),
            full_title: b"[\xb0\xdd\xc3D]\xb5M\xab\xe1\xa9O\xa1H\xa1\xe3".into(),
            money: 3,
            idx: "1234567890@1VtWRel9".into(),
            real_title: b"\xb5M\xab\xe1\xa9O\xa1H\xa1\xe3".into(),
            ..Default::default()
        }),

        _ => None,
    };
    let next_idx = "1234560000@19bUG021";

    LoadGeneralArticlesResult {
        articles: vec![article_summary].into(),
        is_newest: true,
        next_idx: next_idx.into(),
        next_create_time: Time4(1_234_560_000),
        ..Default::default()
    }
}
