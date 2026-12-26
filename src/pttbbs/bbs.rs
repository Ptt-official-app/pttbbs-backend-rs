use super::ptttype::{
    Aidc, Bid, BoardID_t, BoardStatAttr, BrdAttr, ChessCode, FileMode, Filename_t, PERM, PERM2,
    PagerMode, RestrictReason, SubjectType, UFlag, WithMe_t, to_fixed,
};
use super::types::{IS_ALL_GUEST, Time4, cstr_to_string};
use crate::configutil::{ConfigValue, Viper};
use crate::gocompat::base64::Encoding;
use crate::gocompat::error::{Error, Result};
use crate::gocompat::strconv::atoi;
use crate::gocompat::{Bytes, Slice};
use crate::{go_newtype, go_string_type, go_struct};

pub const ERR_INVALID_PARAMS: Error = Error::new("invalid params");
pub const ERR_INVALID_BBOARD_ID: Error = Error::new("invalid bboardID");

go_newtype! {
    #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct UUserID(pub String);

    /// `<bid>_<brdname>`, or only the name when `IS_ALL_GUEST` is set.
    #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct BBoardID(pub String);

    /// The eight characters of the article number.
    #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct ArticleID(pub String);
}

go_string_type!(UUserID, BBoardID, ArticleID);

impl ConfigValue for UUserID {
    fn from_viper(viper: &Viper, prefix: &str, idx: &str) -> Option<Self> {
        viper.get_string(prefix, idx).map(UUserID)
    }
}

pub fn to_bboard_id(bid: Bid, board_id_raw: &BoardID_t) -> BBoardID {
    if !bid.is_valid() {
        return BBoardID::default();
    }
    let brdname = cstr_to_string(board_id_raw).to_text();
    BBoardID(format!("{}_{brdname}", bid.0))
}

impl BBoardID {
    pub fn to_raw(&self) -> Result<(Bid, BoardID_t)> {
        if IS_ALL_GUEST.get() {
            return Ok((Bid(0), to_fixed(self.0.as_bytes())));
        }
        let (bid, brdname) = self.0.split_once('_').ok_or(ERR_INVALID_BBOARD_ID)?;
        let bid = Bid(atoi(bid).map_err(Error::from_display)? as i32);
        if !bid.is_valid() {
            return Err(ERR_INVALID_BBOARD_ID);
        }
        Ok((bid, to_fixed(brdname.as_bytes())))
    }

    /// Panics on an invalid board id, as Go does: it ends as the same status 500.
    pub fn to_brdname(&self) -> String {
        if IS_ALL_GUEST.get() {
            return self.0.clone();
        }
        match self.to_raw() {
            Ok((_, brdname)) => cstr_to_string(&brdname).to_text(),
            Err(e) => panic!("{e}: {self}"),
        }
    }
}

pub fn to_article_id(filename: &Filename_t) -> ArticleID {
    ArticleID(cstr_to_string(&filename.to_aidu().to_aidc().0).to_text())
}

impl ArticleID {
    /// Panics on an id shorter than eight bytes, as Go does: it ends as the same status 500.
    pub fn to_raw(&self) -> Filename_t {
        Aidc(to_fixed(&self.0.as_bytes()[..8])).to_aidu().to_fn()
    }

    pub fn to_filename(&self) -> Filename_t {
        self.to_raw()
    }
}

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct ArticleSummary {
        pub bboard_id: BBoardID => BBoardID json:"bid";
        pub article_id: ArticleID => ArticleID json:"aid";
        pub is_deleted: bool => IsDeleted json:"deleted";
        pub filename: String => Filename json:"filename";
        pub create_time: Time4 => CreateTime json:"create_time";
        pub mtime: Time4 => MTime json:"modified";
        pub recommend: i8 => Recommend json:"recommend";
        pub owner: UUserID => Owner json:"owner";
        pub full_title: Bytes => FullTitle json:"full_title";
        pub money: i32 => Money json:"money";
        pub filemode: FileMode => Filemode json:"mode";
        pub class: Bytes => Class json:"class";
        pub read: bool => Read json:"read";
        pub idx: String => Idx json:"idx";
        pub real_title: Bytes => RealTitle json:"title";
        pub subject_type: SubjectType => SubjectType json:"subject_type";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct BoardDetail {
        pub brdname: String => Brdname json:"brdname";
        pub real_title: Bytes => RealTitle json:"title";
        pub board_class: Bytes => BoardClass json:"class";
        pub board_type: Bytes => BoardType json:"type";
        pub bm: Slice<UUserID> => BM json:"moderators";
        pub brd_attr: BrdAttr => BrdAttr json:"attr";
        pub gid: Bid => Gid json:"pttgid";
        pub bid: Bid => Bid json:"pttbid";
        pub bboard_id: BBoardID => BBoardID json:"bid";
        pub chess_country: ChessCode => ChessCountry json:"chesscountry";
        pub vote_limit_logins: u8 => VoteLimitLogins json:"votelimitlogins";
        pub b_update: Time4 => BUpdate json:"bupdate";
        pub post_limit_logins: u8 => PostLimitLogins json:"postlimitlogins";
        pub b_vote: u8 => BVote json:"bvote";
        pub v_time: Time4 => VTime json:"vtime";
        pub level: PERM => Level json:"level";
        pub perm_reload: Time4 => PermReload json:"permreload";
        pub n_user: i32 => NUser json:"nuser";
        pub post_expire: Bid => PostExpire json:"postexpire";
        pub end_gamble: Time4 => EndGamble json:"endgamble";
        pub post_type: Slice<Bytes> => PostType json:"posttype";
        pub post_type_template: Slice<bool> => PostTypeTemplate json:"posttype_tmpl";
        pub fast_recommend_pause: u8 => FastRecommendPause json:"fastrecommendpause";
        pub vote_limit_badpost: u8 => VoteLimitBadpost json:"votelimitbadpost";
        pub post_limit_bad_post: u8 => PostLimitBadPost json:"postlimitbadpost";
        pub last_post_time: Time4 => LastPostTime json:"last_post_time";
        pub total: i32 => Total json:"total";
        pub idx_by_name: String => IdxByName json:"idx_name";
        pub idx_by_class: String => IdxByClass json:"idx_class";
        pub reason: RestrictReason => Reason json:"reason";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct BoardSummary {
        pub gid: Bid => Gid json:"pttgid";
        pub bid: Bid => Bid json:"pttbid";
        pub bboard_id: BBoardID => BBoardID json:"bid";
        pub brd_attr: BrdAttr => BrdAttr json:"attr";
        pub stat_attr: BoardStatAttr => StatAttr json:"user_attr";
        pub brdname: String => Brdname json:"brdname";
        pub real_title: Bytes => RealTitle json:"title";
        pub board_class: Bytes => BoardClass json:"class";
        pub board_type: Bytes => BoardType json:"type";
        pub bm: Slice<UUserID> => BM json:"moderators";
        pub reason: RestrictReason => Reason json:"reason";
        pub last_post_time: Time4 => LastPostTime json:"last_post_time";
        pub n_user: i32 => NUser json:"number_of_user";
        pub total: i32 => Total json:"total";
        pub read: bool => Read json:"read";
        pub idx_by_name: String => IdxByName json:"idx_name";
        pub idx_by_class: String => IdxByClass json:"idx_class";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct Userec {
        pub version: u32 => Version json:"version";
        pub uuser_id: UUserID => UUserID json:"user_id";
        pub username: String => Username json:"username";
        pub realname: Bytes => Realname json:"realname";
        pub nickname: Bytes => Nickname json:"nickname";
        pub uflag: UFlag => Uflag json:"flag";
        pub userlevel: PERM => Userlevel json:"perm";
        pub numlogindays: u32 => Numlogindays json:"login_days";
        pub numposts: u32 => Numposts json:"posts";
        pub firstlogin: Time4 => Firstlogin json:"first_login";
        pub lastlogin: Time4 => Lastlogin json:"last_login";
        pub lasthost: String => Lasthost json:"last_ip";
        pub money: i32 => Money json:"money";
        pub email: String => Email json:"email";
        pub justify: Bytes => Justify json:"justify";
        pub over18: bool => Over18 json:"over18";
        pub pager_ui_type: u8 => PagerUIType json:"pager_ui";
        pub pager: PagerMode => Pager json:"pager";
        pub invisible: bool => Invisible json:"invisible";
        pub exmailbox: u32 => Exmailbox json:"exmail";
        pub career: Bytes => Career json:"career";
        pub role: u32 => Role json:"role";
        pub last_seen: Time4 => LastSeen json:"last_seen";
        pub time_set_angel: Time4 => TimeSetAngel json:"time_set_angel";
        pub time_play_angel: Time4 => TimePlayAngel json:"time_play_angel";
        pub last_song: Time4 => LastSong json:"last_song";
        pub login_view: u32 => LoginView json:"login_view";
        pub vlcount: u16 => Vlcount json:"violation";
        pub five_win: u16 => FiveWin json:"five_win";
        pub five_lose: u16 => FiveLose json:"five_lose";
        pub five_tie: u16 => FiveTie json:"five_tie";
        pub chc_win: u16 => ChcWin json:"chc_win";
        pub chc_lose: u16 => ChcLose json:"chc_lose";
        pub chc_tie: u16 => ChcTie json:"chc_tie";
        pub conn6_win: u16 => Conn6Win json:"conn6_win";
        pub conn6_lose: u16 => Conn6Lose json:"conn6_lose";
        pub conn6_tie: u16 => Conn6Tie json:"conn6_tie";
        pub go_win: u16 => GoWin json:"go_win";
        pub go_lose: u16 => GoLose json:"go_lose";
        pub go_tie: u16 => GoTie json:"go_tie";
        pub dark_win: u16 => DarkWin json:"dark_win";
        pub dark_lose: u16 => DarkLose json:"dark_lose";
        pub dark_tie: u16 => DarkTie json:"dark_tie";
        pub ua_version: u8 => UaVersion json:"ua_version";
        pub signature: u8 => Signature json:"signature";
        pub bad_post: u8 => BadPost json:"bad_post";
        pub my_angel: UUserID => MyAngel json:"angel";
        pub chess_elo_rating: u16 => ChessEloRating json:"check_rank";
        pub with_me: WithMe_t => WithMe json:"withme";
        pub time_remove_bad_post: Time4 => TimeRemoveBadPost json:"time_remove_bad_post";
        pub time_violate_law: Time4 => TimeViolateLaw json:"time_violate_law";
        pub user_level2: PERM2 => UserLevel2 json:"user_level2";
        pub update_ts2: Time4 => UpdateTS2 json:"update_ts2";
    }
}

pub fn serialize_article_idx_str(summary: &ArticleSummary) -> String {
    format!("{}@{}", summary.create_time.0, summary.article_id)
}

pub fn deserialize_article_idx_str(idx_str: &str) -> Result<(Time4, ArticleID)> {
    let parts: Vec<&str> = idx_str.split('@').collect();
    let [create_time, article_id] = parts[..] else {
        return Err(ERR_INVALID_PARAMS);
    };
    let create_time = Time4(atoi(create_time).map_err(Error::from_display)? as i32);
    let article_id = ArticleID::from(article_id);
    if article_id.to_raw().create_time()? != create_time {
        return Err(ERR_INVALID_PARAMS);
    }
    Ok((create_time, article_id))
}

pub fn serialize_board_idx_by_name_str(brdname: &str) -> String {
    brdname.to_string()
}

pub fn serialize_board_idx_by_class_str(board_class: &[u8], brdname: &str) -> String {
    format!("{}@{brdname}", Encoding::RawUrl.encode(board_class))
}
