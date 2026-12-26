use mongodb::bson::Bson;

use super::*;
use crate::go_struct;
use crate::gocompat::Bytes;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::UUserID;
use crate::pttbbs::ptttype::{PERM, PERM2, PagerMode, UFlag};
use crate::types::NanoTS;

pub static USER_C: CollectionSlot = CollectionSlot::new();

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct User {
        pub version: isize => Version bson: "version";
        pub user_id: UUserID => UserID bson: "user_id";
        pub username: String => Username bson: "username";
        pub username_ns: NanoTS => UsernameNS bson: "username_ns";

        pub family_name: String => FamilyName bson: "familyname";
        pub given_name: String => GivenName bson: "givenname";
        pub locale: String => Locale bson: "locale";

        pub realname: String => Realname bson: "realname";
        pub nickname: String => Nickname bson: "nickname";

        pub is_government_id: bool => IsGovernmentID bson: "is_government_id";
        pub is_government_id_ns: NanoTS => IsGovernmentIDNS bson: "is_government_id_ns";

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

        pub avatar: Bytes => Avatar bson: "avatar";
        pub avatar_nano_ts: NanoTS => AvatarNanoTS bson: "avatar_nano_ts";

        pub cooldown_nano_ts: NanoTS => CooldownNanoTS bson: "cooldown_nano_ts";
        pub cooldown_update_nano_ts: NanoTS => CooldownUpdateNanoTS bson: "cooldown_update_nano_ts";

        pub posttime: isize => Posttime bson: "postitme";
        pub posttime_update_nano_ts: NanoTS => PosttimeUpdateNanoTS bson: "posttime_update_nano_ts";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct UserQuery {
        pub user_id: UUserID => UserID bson: "user_id";
        pub is_deleted: Bson => IsDeleted bson: "deleted,omitempty";
    }
}

pub const USER_USER_ID_B: &str = "user_id";
pub const USER_USERNAME_B: &str = "username";
pub const USER_USERNAME_NS_B: &str = "username_ns";

pub const USER_REALNAME_B: &str = "realname";
pub const USER_NICKNAME_B: &str = "nickname";

pub const USER_IS_GOVERNMENT_ID_B: &str = "is_government_id";
pub const USER_IS_GOVERNMENT_ID_NS_B: &str = "is_government_id_ns";

pub const USER_UFLAG_B: &str = "flag";
pub const USER_USER_LEVEL_B: &str = "perm";
pub const USER_NUMLOGINDAYS_B: &str = "login_days";
pub const USER_NUMPOSTS_B: &str = "posts";
pub const USER_FIRSTLOGIN_B: &str = "first_login_nano_ts";
pub const USER_LASTLOGIN_B: &str = "last_login_nano_ts";
pub const USER_LAST_IP_B: &str = "last_ip";
pub const USER_LAST_HOST_B: &str = "last_host";
pub const USER_MONEY_B: &str = "money";
pub const USER_PTTEMAIL_B: &str = "pttemail";
pub const USER_JUSTIFY_B: &str = "justify";
pub const USER_OVER18_B: &str = "over18";
pub const USER_PAGER_UI_TYPE_B: &str = "pager_ui";
pub const USER_PAGER_B: &str = "pager";
pub const USER_INVISIBLE_B: &str = "hide";
pub const USER_EXMAILBOX_B: &str = "exmail";
pub const USER_CAREER_B: &str = "career";
pub const USER_ROLE_B: &str = "role";
pub const USER_LAST_SEEN_B: &str = "last_seen_nano_ts";
pub const USER_TIME_SET_ANGEL_B: &str = "time_set_angel_nano_ts";
pub const USER_TIME_PLAY_ANGEL_B: &str = "time_play_angel_nano_ts";
pub const USER_LAST_SONG_B: &str = "last_song_nano_ts";
pub const USER_LOGIN_VIEW_B: &str = "login_view";

pub const USER_VLCOUNT_B: &str = "violation";
pub const USER_FIVE_WIN_B: &str = "five_win";
pub const USER_FIVE_LOSE_B: &str = "five_lose";
pub const USER_FIVE_TIE_B: &str = "five_tie";
pub const USER_CHC_WIN_B: &str = "chc_win";
pub const USER_CHC_LOSE_B: &str = "chc_lose";
pub const USER_CHC_TIE_B: &str = "chc_tie";
pub const USER_CONN6_WIN_B: &str = "conn6_win";
pub const USER_CONN6_LOSE_B: &str = "conn6_lose";
pub const USER_CONN6_TIE_B: &str = "conn6_tie";
pub const USER_GO_WIN_B: &str = "go_win";
pub const USER_GO_LOSE_B: &str = "go_lose";
pub const USER_GO_TIE_B: &str = "go_tie";
pub const USER_DARK_WIN_B: &str = "dark_win";
pub const USER_DARK_LOSE_B: &str = "dark_lose";
pub const USER_DARK_TIE_B: &str = "dark_tie";
pub const USER_UA_VERSION_B: &str = "ua_version";

pub const USER_SIGNATURE_B: &str = "signaure";
pub const USER_BAD_POST_B: &str = "bad_post";
pub const USER_MY_ANGEL_B: &str = "angel";

pub const USER_CHESS_ELO_RATING_B: &str = "chess_rank";

pub const USER_TIME_REMOVE_BAD_POST_B: &str = "time_remove_bad_post_nano_ts";
pub const USER_TIME_VIOLATE_LAW_B: &str = "time_violate_law_nano_ts";

pub const USER_IS_DELETED_B: &str = "deleted";
pub const USER_UPDATE_NANO_TS_B: &str = "update_nano_ts";

pub const USER_USER_LEVEL2_B: &str = "perm2";
pub const USER_UPDATE_NANO_TS2_B: &str = "update_nano_ts2";

pub const USER_AVATAR_B: &str = "avatar";
pub const USER_AVATAR_NANO_TS_B: &str = "";

pub const USER_EMAIL_B: &str = "";
pub const USER_EMAIL_NANO_TS_B: &str = "";

pub const USER_TWO_FACTOR_ENABLED_B: &str = "";
pub const USER_TWO_FACTOR_ENABLED_NANO_TS_B: &str = "";

pub const USER_COOLDOWN_NANO_TS_B: &str = "cooldown_nano_ts";
pub const USER_COOLDOWN_UPDATE_NANO_TS_B: &str = "cooldown_update_nano_ts";

pub const USER_POSTTIME_B: &str = "postitme";
pub const USER_POSTTIME_UPDATE_NANO_TS_B: &str = "posttime_update_nano_ts";

pub(super) fn assert_user_fields() -> Result<()> {
    assert_fields::<User, UserQuery>()?;
    assert_fields::<User, UserInfoSummary>()?;
    assert_fields::<User, UserDetail>()?;
    assert_fields::<User, UserNewInfo>()?;
    assert_fields::<User, UserNameInfo>()?;
    assert_fields::<User, UserPermInfo>()?;
    assert_fields::<User, UserPosttime>()?;
    assert_fields::<User, UserUsername>()?;
    assert_fields::<User, UserUsernameOver18>()?;
    assert_fields::<User, UserIsGovernmentID>()?;
    assert_fields::<User, UserIsGovernmentIDOver18>()?;
    assert_fields::<User, UserProfile>()
}
