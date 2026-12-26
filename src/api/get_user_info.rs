use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, ERR_INVALID_USER, Failure, OrFail, UserInfo,
    get_user_perm_info, login_required_path_query,
};
use crate::db::ERR_NO_DOCUMENTS;
use crate::go_struct;
use crate::gocompat::Bytes;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::UUserID;
use crate::pttbbs::ptttype::{
    PAGER_OFF, PERM, PERM_ACCOUNTS, PERM_ACCTREG, PERM_SYSOP, PERM2, PagerMode, UFlag,
};
use crate::schema::{
    UserDetail, UserEmail, UserIDEmail, UserNewInfo, UserPermInfo, get_user_detail_by_username,
    get_user_email_by_user_id, get_user_id_email_by_user_id, get_user_new_info,
};
use crate::types::{NanoTS, Time8, now_nano_ts};

pub const GET_USER_INFO_R: &str = "/user/:username";

/// Shown to the others in place of how the user was verified.
const JUSTIFIED: &str = "(通過認證)";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct GetUserInfoParams {
        pub fields: String => Fields
            json:"fields,omitempty" form:"fields,omitempty" url:"fields,omitempty";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct GetUserInfoPath {
        pub username: String => Username uri:"username";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct GetUserInfoResult {
        pub user_id: UUserID => UserID json:"user_id";
        pub username: String => Username json:"username";
        pub realname: String => Realname json:"realtime";
        pub nickname: String => Nickname json:"nickname";

        pub is_government_id: bool => IsGovernmentID json:"is_government_id";

        pub uflag: UFlag => Uflag json:"flag";
        pub userlevel: PERM => Userlevel json:"perm";
        pub numlogindays: isize => Numlogindays json:"login_days";
        pub numposts: isize => Numposts json:"posts";
        pub firstlogin: Time8 => Firstlogin json:"first_login";
        pub lastlogin: Time8 => Lastlogin json:"last_login";
        pub last_ip: String => LastIP json:"last_ip";
        /// ip 的中文呈現, 外國則為國家.
        pub last_host: String => LastHost json:"last_host";

        pub money: isize => Money json:"money";
        pub ptt_email: String => PttEmail json:"pttemail";
        pub justify: String => Justify json:"justify";
        pub over18: bool => Over18 json:"over18";

        /// 呼叫器界面類別 (was: WATER_*)
        pub pager_ui_type: u8 => PagerUIType json:"pager_ui";
        /// 呼叫器狀態
        pub pager: PagerMode => Pager json:"pager";
        pub invisible: bool => Invisible json:"invisible";
        pub exmailbox: u32 => Exmailbox json:"exmail";

        pub career: String => Career json:"career";
        pub role: u32 => Role json:"role";
        pub last_seen: Time8 => LastSeen json:"last_seen";
        pub time_set_angel: Time8 => TimeSetAngel json:"time_set_angel";
        pub time_play_angel: Time8 => TimePlayAngel json:"time_play_angel";

        pub last_song: Time8 => LastSong json:"last_song";
        pub login_view: u32 => LoginView json:"login_view";

        pub vlcount: isize => Vlcount json:"violation";
        pub five_win: isize => FiveWin json:"five_win";
        pub five_lose: isize => FiveLose json:"five_lose";
        pub five_tie: isize => FiveTie json:"five_tie";
        pub chc_win: isize => ChcWin json:"chc_win";
        pub chc_lose: isize => ChcLose json:"chc_lose";
        pub chc_tie: isize => ChcTie json:"chc_tie";
        pub conn6_win: isize => Conn6Win json:"conn6_win";
        pub conn6_lose: isize => Conn6Lose json:"conn6_lose";
        pub conn6_tie: isize => Conn6Tie json:"conn6_tie";
        pub go_win: isize => GoWin json:"go_win";
        pub go_lose: isize => GoLose json:"go_lose";
        pub go_tie: isize => GoTie json:"go_tie";
        pub dark_win: isize => DarkWin json:"dark_win";
        pub dark_lose: isize => DarkLose json:"dark_lose";
        /// 暗棋戰績 和
        pub dark_tie: isize => DarkTie json:"dark_tie";
        /// 象棋等級
        pub chess_elo_rating: isize => ChessEloRating json:"chess_rank";

        pub ua_version: u8 => UaVersion json:"ua_version";

        /// 慣用簽名檔
        pub signature: u8 => Signature json:"signaure";
        /// 評價為壞文章數
        pub bad_post: isize => BadPost json:"bad_post";
        /// 我的小天使
        pub my_angel: UUserID => MyAngel json:"angel";

        pub time_remove_bad_post: Time8 => TimeRemoveBadPost json:"time_remove_bad_post";
        pub time_violate_law: Time8 => TimeViolateLaw json:"time_violate_law";

        pub is_deleted: bool => IsDeleted json:"deleted";
        pub update_ts: Time8 => UpdateTS json:"update_ts";

        // Without a name for JSON, as in Go.
        pub user_level2: PERM2 => UserLevel2 bson:"perm2";
        pub update_ts2: Time8 => UpdateTS2 bson:"update_ts2";

        pub avatar: Bytes => Avatar json:"avatar";
        pub avatar_ts: Time8 => AvatarTS json:"avatar_ts";

        pub email: String => Email json:"email";
        pub email_ts: Time8 => EmailTS json:"email_ts";

        pub two_factor_enabled: bool => TwoFactorEnabled json:"twofactor_enabled";
        pub two_factor_enabled_ts: Time8 => TwoFactorEnabledTS json:"twofactor_enabled_ts";

        pub id_email: String => IDEmail json:"idemail";
        pub id_email_set: bool => IDEmailSet json:"idemail_set";
        pub id_email_ts: Time8 => IDEmailTS json:"idemail_ts";

        pub token_user: UUserID => TokenUser json:"tokenuser";
    }
}

pub async fn get_user_info_wrapper(request: ApiRequest) -> Response {
    let (params, path) = Default::default();
    login_required_path_query(get_user_info, params, path, request).await
}

pub async fn get_user_info(
    _remote_addr: &str,
    user: &UserInfo,
    _params: &GetUserInfoParams,
    path: &GetUserInfoPath,
    _c: &Context,
) -> ApiResult<GetUserInfoResult> {
    get_user_info_core(user, get_user_detail_by_username(&path.username)).await
}

/// `user_detail` belongs to the user that `user` asks for.
pub(super) async fn get_user_info_core(
    user: &UserInfo,
    user_detail: impl Future<Output = Result<UserDetail>>,
) -> ApiResult<GetUserInfoResult> {
    let user_perm_info = get_user_perm_info(&user.user_id).await.or_fail(500)?;
    let user_perm_info = user_perm_info.ok_or(Failure::new(500, ERR_INVALID_USER))?;

    let update_nano_ts = now_nano_ts();

    let user_detail = user_detail.await.map_err(|e| {
        let status_code = if e == ERR_NO_DOCUMENTS { 404 } else { 500 };
        Failure::new(status_code, e)
    })?;

    let query_user_id = &user_detail.user_id;
    let user_new_info = get_user_new_info(query_user_id).await.or_fail(500)?;
    let user_id_email = get_user_id_email_by_user_id(query_user_id, update_nano_ts);
    let user_id_email = user_id_email.await.or_fail(500)?;
    let user_email = get_user_email_by_user_id(query_user_id)
        .await
        .or_fail(500)?;

    Ok(GetUserInfoResult::new(
        user_detail,
        user_new_info.unwrap_or_default(),
        user_id_email.unwrap_or_default(),
        user_email.unwrap_or_default(),
        &user_perm_info,
    ))
}

impl GetUserInfoResult {
    pub fn new(
        mut user_detail: UserDetail,
        user_new_info: UserNewInfo,
        mut user_id_email: UserIDEmail,
        mut user_email: UserEmail,
        user_perm_info: &UserPermInfo,
    ) -> Self {
        let admins = PERM_SYSOP | PERM_ACCOUNTS | PERM_ACCTREG;
        let is_all_info = user_perm_info.user_id == user_detail.user_id
            || user_perm_info.userlevel.has_user_perm(admins);
        if !is_all_info {
            user_id_email = UserIDEmail::default();
            user_email = UserEmail::default();
            hide_private_info(&mut user_detail);
        }

        GetUserInfoResult {
            user_id: user_detail.user_id,
            username: user_detail.username,
            realname: user_detail.realname,
            nickname: user_detail.nickname,

            is_government_id: user_detail.is_government_id,

            uflag: user_detail.uflag,
            userlevel: user_detail.userlevel,
            numlogindays: user_detail.numlogindays,
            numposts: user_detail.numposts,
            firstlogin: user_detail.firstlogin.to_time8(),
            lastlogin: user_detail.lastlogin.to_time8(),
            last_ip: user_detail.last_ip,
            last_host: user_detail.last_host,

            money: user_detail.money,
            ptt_email: user_detail.ptt_email,
            justify: user_detail.justify,
            over18: user_detail.over18,

            pager_ui_type: user_detail.pager_ui_type,
            pager: user_detail.pager,
            invisible: user_detail.invisible,
            exmailbox: user_detail.exmailbox,

            career: user_detail.career,
            role: user_detail.role,
            last_seen: user_detail.last_seen.to_time8(),
            time_set_angel: user_detail.time_set_angel.to_time8(),
            time_play_angel: user_detail.time_play_angel.to_time8(),

            last_song: user_detail.last_song.to_time8(),
            login_view: user_detail.login_view,

            vlcount: user_detail.vlcount,
            five_win: user_detail.five_win,
            five_lose: user_detail.five_lose,
            five_tie: user_detail.five_tie,
            chc_win: user_detail.chc_win,
            chc_lose: user_detail.chc_lose,
            chc_tie: user_detail.chc_tie,
            conn6_win: user_detail.conn6_win,
            conn6_lose: user_detail.conn6_lose,
            conn6_tie: user_detail.conn6_tie,
            go_win: user_detail.go_win,
            go_lose: user_detail.go_lose,
            go_tie: user_detail.go_tie,
            dark_win: user_detail.dark_win,
            dark_lose: user_detail.dark_lose,
            dark_tie: user_detail.dark_tie,
            ua_version: user_detail.ua_version,

            signature: user_detail.signature,
            bad_post: user_detail.bad_post,
            my_angel: user_detail.my_angel,

            chess_elo_rating: user_detail.chess_elo_rating,

            time_remove_bad_post: user_detail.time_remove_bad_post.to_time8(),
            time_violate_law: user_detail.time_violate_law.to_time8(),

            is_deleted: user_detail.is_deleted,
            update_ts: user_detail.update_nano_ts.to_time8(),

            user_level2: user_detail.user_level2,
            update_ts2: user_detail.update_nano_ts2.to_time8(),

            avatar: user_new_info.avatar,
            avatar_ts: user_new_info.avatar_nano_ts.to_time8(),

            email: user_email.email,
            email_ts: user_email.update_nano_ts.to_time8(),

            id_email: user_id_email.id_email,
            id_email_ts: user_id_email.update_nano_ts.to_time8(),
            id_email_set: user_id_email.is_set,

            token_user: user_perm_info.user_id.clone(),
            ..Default::default()
        }
    }
}

/// Only the user and the admins see these.
fn hide_private_info(user_detail: &mut UserDetail) {
    let is_justified = !user_detail.justify.is_empty();
    *user_detail = UserDetail {
        uflag: UFlag::default(),
        ptt_email: String::new(),
        justify: if is_justified {
            JUSTIFIED.to_string()
        } else {
            String::new()
        },

        pager_ui_type: 0,
        pager: PAGER_OFF,

        login_view: 0,
        ua_version: 0,

        my_angel: UUserID::default(),

        time_remove_bad_post: NanoTS(0),
        time_violate_law: NanoTS(0),

        realname: String::new(),
        is_government_id: false,
        last_ip: String::new(),
        over18: false,
        invisible: false,
        career: String::new(),
        role: 0,
        userlevel: PERM::default(),
        ..std::mem::take(user_detail)
    };
}
