use std::sync::LazyLock;

use crate::apitypes::BoardSummary;
use crate::go_struct;
use crate::gocompat::Slice;
use crate::pttbbs::ptttype::BRD_POSTMASK;

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BoardListResult_t {
        pub list: Slice<Option<BoardSummary>> => List json:"list";
        pub next_idx: String => NextIdx json:"next_idx";
    }
}

pub static BOARD_LIST_RESULT: LazyLock<BoardListResult_t> = LazyLock::new(|| BoardListResult_t {
    list: vec![
        Some(BoardSummary {
            fboard_id: "WhoAmI".into(),
            brdname: "WhoAmI".into(),
            title: "我～是～誰？～".into(),
            board_type: "◎".into(),
            category: "嘰哩".into(),
            n_user: 39,
            bms: vec!["okcool".into(), "teemo".into()].into(),
            read: true,
            total: 134,
            ..Default::default()
        }),
        Some(BoardSummary {
            fboard_id: "ALLPOST".into(),
            brdname: "ALLPOST".into(),
            title: "所有文章都底家".into(),
            brd_attr: BRD_POSTMASK,
            board_type: "◎".into(),
            category: "嘰哩".into(),
            n_user: 234,
            bms: vec!["test1".into()].into(),
            read: false,
            total: 123124,
            ..Default::default()
        }),
    ]
    .into(),
    next_idx: "3".into(),
});
