use std::sync::LazyLock;

use crate::apitypes::ArticleSummary;
use crate::go_struct;
use crate::gocompat::Slice;
use crate::pttbbs::bbs::UUserID;
use crate::types::Time8;

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct ArticleListResult_t {
        pub list: Slice<Option<ArticleSummary>> => List json:"list";
        pub next_idx: String => NextIdx json:"next_idx";

        pub token_user: UUserID => TokenUser json:"tokenuser,omitempty";
    }
}

pub static ARTICLE_LIST_RESULT: LazyLock<ArticleListResult_t> =
    LazyLock::new(|| ArticleListResult_t {
        list: vec![
            Some(ArticleSummary {
                fboard_id: "WhoAmI".into(),
                article_id: "M.1234567890.A.123".into(),
                is_deleted: false,
                create_time: Time8(1234567890),
                mtime: Time8(1234567888),
                recommend: 8,
                owner: "okcool".into(),
                title: "[問題]然後呢？～".into(),
                class: "問題".into(),
                money: 5,
                url: "http://localhost/bbs/test/M.1234567890.A.123".into(),
                ..Default::default()
            }),
            Some(ArticleSummary {
                fboard_id: "WhoAmI".into(),
                article_id: "M.1234567900.A.125".into(),
                is_deleted: true,
                create_time: Time8(1234567900),
                mtime: Time8(1234567898),
                recommend: -20,
                owner: "somebody".into(),
                title: "再來呢？～".into(),
                money: 123,
                url: "http://localhost/bbs/test/M.1234567900.A.125".into(),
                ..Default::default()
            }),
            Some(ArticleSummary {
                fboard_id: "WhoAmI".into(),
                article_id: "M.1234568900.A.125".into(),
                is_deleted: false,
                create_time: Time8(1234568900),
                mtime: Time8(1234568898),
                recommend: -20,
                owner: "somebody2".into(),
                title: "還有呢？～".into(),
                money: 123,
                url: "http://localhost/bbs/test/M.1234568900.A.125".into(),
                ..Default::default()
            }),
        ]
        .into(),
        next_idx: "5".into(),
        ..Default::default()
    });
