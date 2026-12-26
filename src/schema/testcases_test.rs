//! Variables of the Go file `testcases_test.go`. The larger ones are in `fixture::schema_var`.

use super::*;
use crate::pttbbs::bbs::Userec;
use crate::pttbbs::ptttype::{PERM, PagerMode, UFlag};
use crate::pttbbs::types::Time4;
use crate::types::NanoTS;

pub(super) fn test_user0() -> Userec {
    Userec {
        uuser_id: "test_userid".into(),
        username: "test_username".into(),
        realname: b"test_realname".into(),
        nickname: b"test_nickname".into(),

        uflag: UFlag(1),
        userlevel: PERM(2),
        numlogindays: 11,
        numposts: 12,
        firstlogin: Time4(1234567890),
        lastlogin: Time4(1234567891),
        lasthost: "localhost".into(),

        money: 13,
        email: "test@ptt.test".into(),
        justify: b"Email: test@ptt.test 12/23/2008 12:13:20".into(),
        over18: true,

        pager_ui_type: 1,
        pager: PagerMode(12),
        invisible: false,
        exmailbox: 10,

        career: b"test_career".into(),
        role: 1,
        last_seen: Time4(1234567892),
        time_set_angel: Time4(1234567893),
        time_play_angel: Time4(1234567894),

        last_song: Time4(1234567895),
        login_view: 1,

        vlcount: 12,
        five_win: 13,
        five_lose: 14,
        five_tie: 15,

        ua_version: 3,

        signature: 3,
        bad_post: 12,
        my_angel: "test_myangel".into(),

        chess_elo_rating: 1,

        time_remove_bad_post: Time4(1234567895),
        time_violate_law: Time4(1234567897),
        ..Default::default()
    }
}

pub(super) fn test_user_detail0() -> UserDetail {
    UserDetail {
        user_id: "test_userid".into(),
        username: "test_username".into(),
        realname: "test_realname".into(),
        nickname: "test_nickname".into(),

        uflag: UFlag(1),
        userlevel: PERM(2),
        numlogindays: 11,
        numposts: 12,
        firstlogin: NanoTS(1234567890000000000),
        lastlogin: NanoTS(1234567891000000000),
        last_ip: "localhost".into(),
        last_host: "localhost".into(),

        money: 13,
        ptt_email: "test@ptt.test".into(),
        justify: "Email: test@ptt.test 12/23/2008 12:13:20".into(),
        over18: true,

        pager_ui_type: 1,
        pager: PagerMode(12),
        invisible: false,
        exmailbox: 10,

        career: "test_career".into(),
        role: 1,
        last_seen: NanoTS(1234567892000000000),
        time_set_angel: NanoTS(1234567893000000000),
        time_play_angel: NanoTS(1234567894000000000),

        last_song: NanoTS(1234567895000000000),
        login_view: 1,

        vlcount: 12,
        five_win: 13,
        five_lose: 14,
        five_tie: 15,

        ua_version: 3,

        signature: 3,
        bad_post: 12,
        my_angel: "test_myangel".into(),

        chess_elo_rating: 1,

        time_remove_bad_post: NanoTS(1234567895000000000),
        time_violate_law: NanoTS(1234567897000000000),

        update_nano_ts: NanoTS(123456790000000000),
        ..Default::default()
    }
}

pub(super) fn test_user_info_summary0() -> UserInfoSummary {
    UserInfoSummary {
        user_id: "test_userid".into(),
        update_nano_ts: NanoTS(1234567890000000003),
        ..Default::default()
    }
}

pub(super) fn test_fav_meta0() -> UserFavoritesMeta {
    UserFavoritesMeta {
        user_id: "SYSOP".into(),
        update_nano_ts: NanoTS(1234567890000000000),
        mtime: NanoTS(1234567890000000000),
        folder_meta: FolderMeta {
            fav_num: 7,
            n_boards: 3,
            n_lines: 2,
            n_folders: 1,
        },
        ..Default::default()
    }
}

pub(super) fn test_fav_meta1() -> UserFavoritesMeta {
    UserFavoritesMeta {
        user_id: "SYSOP".into(),
        update_nano_ts: NanoTS(1234567890000000001),
        mtime: NanoTS(1234567890000000001),
        folder_meta: FolderMeta {
            fav_num: 8,
            n_boards: 2,
            n_lines: 2,
            n_folders: 2,
        },
        ..Default::default()
    }
}
