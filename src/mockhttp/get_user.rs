use crate::pttbbs::bbs::{UUserID, Userec};
use crate::pttbbs::ptttype::{PERM, PagerMode, UFlag};
use crate::pttbbs::types::Time4;

pub fn get_user() -> Userec {
    Userec {
        uuser_id: UUserID::from("SYSOP"),
        username: "SYSOP".into(),
        realname: b"test_sysop".into(),
        nickname: b"test_nickname".into(),
        uflag: UFlag(1),
        userlevel: PERM(7),
        numlogindays: 1,
        numposts: 2,
        firstlogin: Time4(1_234_567_890),
        lastlogin: Time4(1_234_567_891),
        lasthost: "127.0.0.1".into(),
        money: 11,
        email: "test@ptt.test".into(),
        justify: b"email: test@ptt.test".into(),
        over18: true,
        pager_ui_type: 1,
        pager: PagerMode(10),
        exmailbox: 120,
        career: b"test-career".into(),
        role: 12,
        last_seen: Time4(1_234_567_893),
        time_set_angel: Time4(1_234_567_894),
        time_play_angel: Time4(1_234_567_895),
        last_song: Time4(1_234_567_900),
        login_view: 12,
        vlcount: 123,
        five_win: 124,
        five_lose: 125,
        signature: 6,
        bad_post: 134,
        my_angel: UUserID::from("myangel"),
        chess_elo_rating: 126,
        ..Default::default()
    }
}
