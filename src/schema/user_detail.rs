use super::utils::{not_exists, updated_before};
use super::*;
use crate::gocompat::error::Result;
use crate::pttbbs::api::GUEST;
use crate::pttbbs::bbs::{UUserID, Userec};
use crate::pttbbs::ptttype::{PERM, PERM_BASIC, PERM2, PagerMode, UFlag};
use crate::types::{NanoTS, big5_to_utf8, time4_to_nano_ts};
use crate::{bson_m, go_struct};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct UserDetail {
        pub user_id: UUserID => UserID bson: "user_id";
        pub username: String => Username bson: "username";
        pub realname: String => Realname bson: "realname";
        pub nickname: String => Nickname bson: "nickname";

        pub is_government_id: bool => IsGovernmentID bson: "is_government_id";

        pub uflag: UFlag => Uflag bson: "flag";
        pub userlevel: PERM => Userlevel bson: "perm";
        /// 考慮透過 db-count, 但是可能無法跟以前版本相容
        pub numlogindays: isize => Numlogindays bson: "login_days";
        /// 考慮透過 db-count, 因為 post 可能會被消失, 但是這個欄位不應該因為被消失的而減少? (poster 主動消失的需要減少)?
        pub numposts: isize => Numposts bson: "posts";
        pub firstlogin: NanoTS => Firstlogin bson: "first_login_nano_ts";
        /// 考慮透過 db-max, 但是可能在拉 user-detail 時會花很多時間.
        pub lastlogin: NanoTS => Lastlogin bson: "last_login_nano_ts";
        pub last_ip: String => LastIP bson: "last_ip";
        /// last-ip 的中文呈現, 外國則為國家.
        pub last_host: String => LastHost bson: "last_host";

        pub money: isize => Money bson: "money";
        pub ptt_email: String => PttEmail bson: "pttemail";
        pub justify: String => Justify bson: "justify";
        pub over18: bool => Over18 bson: "over18";

        /// 呼叫器界面類別 (was: WATER_*)
        pub pager_ui_type: u8 => PagerUIType bson: "pager_ui";
        /// 呼叫器狀態
        pub pager: PagerMode => Pager bson: "pager";
        pub invisible: bool => Invisible bson: "hide";
        pub exmailbox: u32 => Exmailbox bson: "exmail";

        pub career: String => Career bson: "career";
        pub role: u32 => Role bson: "role";
        pub last_seen: NanoTS => LastSeen bson: "last_seen_nano_ts";
        pub time_set_angel: NanoTS => TimeSetAngel bson: "time_set_angel_nano_ts";
        pub time_play_angel: NanoTS => TimePlayAngel bson: "time_play_angel_nano_ts";

        pub last_song: NanoTS => LastSong bson: "last_song_nano_ts";
        pub login_view: u32 => LoginView bson: "login_view";

        pub vlcount: isize => Vlcount bson: "violation";
        pub five_win: isize => FiveWin bson: "five_win";
        pub five_lose: isize => FiveLose bson: "five_lose";
        pub five_tie: isize => FiveTie bson: "five_tie";
        pub chc_win: isize => ChcWin bson: "chc_win";
        pub chc_lose: isize => ChcLose bson: "chc_lose";
        pub chc_tie: isize => ChcTie bson: "chc_tie";
        pub conn6_win: isize => Conn6Win bson: "conn6_win";
        pub conn6_lose: isize => Conn6Lose bson: "conn6_lose";
        pub conn6_tie: isize => Conn6Tie bson: "conn6_tie";
        pub go_win: isize => GoWin bson: "go_win";
        pub go_lose: isize => GoLose bson: "go_lose";
        pub go_tie: isize => GoTie bson: "go_tie";
        pub dark_win: isize => DarkWin bson: "dark_win";
        pub dark_lose: isize => DarkLose bson: "dark_lose";
        /// 暗棋戰績 和
        pub dark_tie: isize => DarkTie bson: "dark_tie";
        pub ua_version: u8 => UaVersion bson: "ua_version";

        /// 慣用簽名檔
        pub signature: u8 => Signature bson: "signaure";
        /// 評價為壞文章數
        pub bad_post: isize => BadPost bson: "bad_post";
        /// 我的小天使
        pub my_angel: UUserID => MyAngel bson: "angel";

        /// 象棋等級
        pub chess_elo_rating: isize => ChessEloRating bson: "chess_rank";

        pub time_remove_bad_post: NanoTS => TimeRemoveBadPost bson: "time_remove_bad_post_nano_ts";
        pub time_violate_law: NanoTS => TimeViolateLaw bson: "time_violate_law_nano_ts";

        pub is_deleted: bool => IsDeleted bson: "deleted,omitempty";
        pub update_nano_ts: NanoTS => UpdateNanoTS bson: "update_nano_ts";

        pub user_level2: PERM2 => UserLevel2 bson: "perm2";
        pub update_nano_ts2: NanoTS => UpdateNanoTS2 bson: "update_nano_ts2";
    }
}

impl UserDetail {
    pub fn new_guest(update_nano_ts: NanoTS) -> Self {
        let guest = GUEST.get();
        UserDetail {
            user_id: UUserID(guest.clone()),
            username: guest.clone(),
            realname: guest.clone(),
            nickname: guest.clone(),

            userlevel: PERM_BASIC,

            justify: guest,
            over18: true,

            update_nano_ts,
            ..Default::default()
        }
    }

    pub fn new(user_b: &Userec, update_nano_ts: NanoTS) -> Self {
        UserDetail {
            user_id: user_b.uuser_id.clone(),
            username: user_b.username.clone(),
            realname: big5_to_utf8(&user_b.realname),
            nickname: big5_to_utf8(&user_b.nickname),

            uflag: user_b.uflag,
            userlevel: user_b.userlevel,
            numlogindays: user_b.numlogindays as isize,
            numposts: user_b.numposts as isize,
            firstlogin: time4_to_nano_ts(user_b.firstlogin),
            lastlogin: time4_to_nano_ts(user_b.lastlogin),
            last_ip: user_b.lasthost.clone(),
            last_host: user_b.lasthost.clone(),

            money: user_b.money as isize,
            ptt_email: user_b.email.clone(),
            justify: big5_to_utf8(&user_b.justify),
            over18: user_b.over18,

            pager_ui_type: user_b.pager_ui_type,
            pager: user_b.pager,
            invisible: user_b.invisible,
            exmailbox: user_b.exmailbox,

            career: big5_to_utf8(&user_b.career),
            role: user_b.role,
            last_seen: time4_to_nano_ts(user_b.last_seen),
            time_set_angel: time4_to_nano_ts(user_b.time_set_angel),
            time_play_angel: time4_to_nano_ts(user_b.time_play_angel),

            last_song: time4_to_nano_ts(user_b.last_song),
            login_view: user_b.login_view,

            vlcount: user_b.vlcount as isize,
            five_win: user_b.five_win as isize,
            five_lose: user_b.five_lose as isize,
            five_tie: user_b.five_tie as isize,
            chc_win: user_b.chc_win as isize,
            chc_lose: user_b.chc_lose as isize,
            chc_tie: user_b.chc_tie as isize,
            conn6_win: user_b.conn6_win as isize,
            conn6_lose: user_b.conn6_lose as isize,
            conn6_tie: user_b.conn6_tie as isize,
            go_win: user_b.go_win as isize,
            go_lose: user_b.go_lose as isize,
            go_tie: user_b.go_tie as isize,
            dark_win: user_b.dark_win as isize,
            dark_lose: user_b.dark_lose as isize,
            dark_tie: user_b.dark_tie as isize,
            ua_version: user_b.ua_version,

            signature: user_b.signature,
            bad_post: user_b.bad_post.into(),
            my_angel: user_b.my_angel.clone(),

            chess_elo_rating: user_b.chess_elo_rating as isize,

            time_remove_bad_post: time4_to_nano_ts(user_b.time_remove_bad_post),
            time_violate_law: time4_to_nano_ts(user_b.time_violate_law),

            update_nano_ts,

            user_level2: user_b.user_level2,
            update_nano_ts2: time4_to_nano_ts(user_b.update_ts2),
            ..Default::default()
        }
    }
}

pub async fn get_user_detail_by_username(username: &str) -> Result<UserDetail> {
    let query = bson_m! { USER_USERNAME_B => username.to_string() };
    let fields = get_fields::<User, UserDetail>();
    USER_C.get().find_one(&query, Some(&fields)).await
}

pub async fn get_user_detail_by_user_id(user_id: &UUserID) -> Result<UserDetail> {
    let query = bson_m! { USER_USER_ID_B => *user_id };
    let fields = get_fields::<User, UserDetail>();
    USER_C.get().find_one(&query, Some(&fields)).await
}

/// Err: `ERR_NO_MATCH` if the stored user is deleted, or not older than `user`.
pub async fn update_user_detail(user: &UserDetail) -> Result<()> {
    let user_c = USER_C.get();
    let query = bson_m! { USER_USER_ID_B => user.user_id };
    let r = user_c.create_only(&query, user).await?;
    if r.upserted_count > 0 {
        return Ok(());
    }

    let not_deleted = query.with(USER_IS_DELETED_B, &not_exists());
    let older = updated_before(&not_deleted, USER_UPDATE_NANO_TS_B, user.update_nano_ts);
    let r = user_c.update_one_only(&older, user).await?;
    if r.matched_count == 0 {
        return Err(ERR_NO_MATCH);
    }
    Ok(())
}
