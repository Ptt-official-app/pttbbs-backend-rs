use super::{Board, Post};
use crate::pttbbs::ptttype::BRD_POSTMASK;

/// Go declares four more boards that nothing uses.
pub(super) fn hot_boards() -> Vec<Board> {
    vec![
        Board {
            parent: 5,
            bid: 10,
            name: "WhoAmI".into(),
            title: "呵呵，猜猜我是誰！".into(),
            bclass: "嘰哩".into(),
            ..Default::default()
        },
        Board {
            parent: 2,
            bid: 1,
            attributes: BRD_POSTMASK.0,
            name: "SYSOP".into(),
            title: "站長好!".into(),
            bclass: "嘰哩".into(),
            ..Default::default()
        },
        Board {
            parent: 5,
            bid: 8,
            name: "Note".into(),
            title: "動態看板及歌曲投稿".into(),
            bclass: "嘰哩".into(),
            ..Default::default()
        },
    ]
}

/// `testArticle0` to `testArticle6`.
pub(super) fn who_am_i_articles() -> Vec<Post> {
    vec![
        Post {
            filename: "M.1584665022.A.ED0".into(),
            raw_date: "2020/03/20 09:43:42".into(),
            num_ratings: 17,
            owner: "hellohiro".into(),
            title: "[問卦] 為何打麻將叫賭博但買股票叫投資？".into(),
            modified_nsec: 1_644_506_386_000_000_000,
            ..Default::default()
        },
        Post {
            index: 1,
            filename: "M.1608386280.A.BC9".into(),
            raw_date: "2020/12/19 21:58:00".into(),
            num_ratings: 9,
            owner: "SYSOP".into(),
            title: "[心得] 測試一下特殊字～".into(),
            modified_nsec: 1_608_386_280_000_000_000,
            ..Default::default()
        },
        Post {
            index: 2,
            filename: "M.1608388506.A.85D".into(),
            raw_date: "2020/12/19 22:35:06".into(),
            num_ratings: 9,
            owner: "SYSOP".into(),
            title: "[閒聊] 所以特殊字真的是有綠色的∼".into(),
            modified_nsec: 1_608_386_280_000_000_000,
            ..Default::default()
        },
        Post {
            index: 3,
            filename: "M.1607202240.A.30D".into(),
            raw_date: "2020/12/06 05:04:00".into(),
            num_ratings: 23,
            owner: "cheinshin".into(),
            title: "[新聞] TVBS六都民調 侯奪冠、盧升第四、柯墊底".into(),
            modified_nsec: 1_607_202_240_000_000_000,
            ..Default::default()
        },
        Post {
            index: 4,
            filename: "M.1607937174.A.081".into(),
            raw_date: "2020/12/14 17:12:54".into(),
            num_ratings: 3,
            owner: "teemo".into(),
            title: "[閒聊] 新書的情報".into(),
            modified_nsec: 1_607_937_100_000_000_000,
            ..Default::default()
        },
        Post {
            index: 5,
            filename: "M.1234567890.A.123".into(),
            raw_date: "2009/02/14 07:30:00".into(),
            num_ratings: 8,
            owner: "okcool".into(),
            title: "[問題]然後呢？～".into(),
            modified_nsec: 1_234_567_889_000_000_000,
            ..Default::default()
        },
        Post {
            index: 6,
            filename: "M.1234560000.A.081".into(),
            raw_date: "2009/02/14 05:20:00".into(),
            num_ratings: 13,
            owner: "SYSOP".into(),
            title: "[問題]這是 SYSOP".into(),
            modified_nsec: 1_234_560_000_000_000_000,
            ..Default::default()
        },
    ]
}

/// `testArticle7` and `testArticle8`.
pub(super) fn sysop_articles() -> Vec<Post> {
    vec![
        Post {
            index: 7,
            filename: "M.1607937176.A.081".into(),
            raw_date: "2020/12/14 17:12:54".into(),
            num_ratings: 13,
            owner: "SYSOP".into(),
            title: "[心得] 測試一下特殊字～".into(),
            modified_nsec: 1_607_937_100_000_000_000,
            ..Default::default()
        },
        Post {
            index: 8,
            filename: "M.1234567892.A.123".into(),
            raw_date: "2009/02/14 07:30:02".into(),
            num_ratings: 24,
            owner: "teemo".into(),
            title: "[問題]然後呢？～".into(),
            modified_nsec: 1_234_567_889_000_000_000,
            ..Default::default()
        },
    ]
}
