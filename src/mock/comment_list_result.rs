use std::sync::LazyLock;

use crate::apitypes::Comment;
use crate::go_struct;
use crate::gocompat::Slice;
use crate::types::{Rune, Time8};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct CommentListResult_t {
        pub list: Slice<Option<Comment>> => List json:"list";
        pub next_idx: String => NextIdx json:"next_idx";
    }
}

/// A line of a single rune without a color.
fn content(utf8: &str) -> Slice<Slice<Option<Rune>>> {
    let rune = Rune {
        utf8: utf8.into(),
        ..Default::default()
    };
    vec![vec![Some(rune)].into()].into()
}

pub static COMMENT_LIST_RESULT: LazyLock<CommentListResult_t> =
    LazyLock::new(|| CommentListResult_t {
        list: vec![
            Some(Comment {
                fboard_id: "WhoAmI".into(),
                farticle_id: "M.1234567890.A.123".into(),
                comment_id: "alasdjfksj".into(),
                ref_id: "bbasdkfjs".into(),
                is_deleted: false,
                create_time: Time8(1345678901),
                owner: "ckoool".into(),
                content: content("怎麼了嗎？～"),
                ip: "localhost".into(),
                host: "我家".into(),
                ..Default::default()
            }),
            Some(Comment {
                fboard_id: "WhoAmI".into(),
                farticle_id: "M.1234567890.A.123".into(),
                comment_id: "bcdasdjfksj".into(),
                ref_id: "bdfsdkfjs".into(),
                is_deleted: false,
                create_time: Time8(1345678902),
                owner: "teamore".into(),
                content: content("真的嗎？～"),
                ip: "localhost".into(),
                host: "全家".into(),
                ..Default::default()
            }),
            Some(Comment {
                fboard_id: "WhoAmI".into(),
                farticle_id: "M.1234567890.A.123".into(),
                comment_id: "bcdDFsdjfksj".into(),
                ref_id: "bdfsdkfjs".into(),
                is_deleted: true,
                create_time: Time8(1345688902),
                owner: "tealess".into(),
                content: content("真的假的？～"),
                ip: "localhost".into(),
                host: "妳家".into(),
                ..Default::default()
            }),
            Some(Comment {
                fboard_id: "WhoAmI".into(),
                farticle_id: "M.1234567890.A.123".into(),
                comment_id: "bcdDsadFsdjfksj".into(),
                ref_id: "bdfsdkfjs".into(),
                is_deleted: true,
                create_time: Time8(1345700902),
                owner: "ok2".into(),
                content: content("然後呢？～"),
                ip: "localhost".into(),
                host: "大家".into(),
                ..Default::default()
            }),
        ]
        .into(),
        next_idx: "10".into(),
    });
