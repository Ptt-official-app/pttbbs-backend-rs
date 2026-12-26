use super::*;
use crate::go_struct;
use crate::gocompat::Slice;
use crate::pttbbs::bbs::UUserID;
use crate::pttbbs::ptttype::{Bid, BrdAttr, ChessCode, PERM};
use crate::schema::{self, LevelIdx};
use crate::types::Time8;

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BoardDetail {
        pub fboard_id: FBoardID => FBoardID json:"bid";
        pub brdname: String => Brdname json:"brdname";
        pub title: String => Title json:"title";
        pub brd_attr: BrdAttr => BrdAttr json:"flag";
        pub board_type: String => BoardType json:"type";
        pub category: String => Category json:"class";
        pub n_user: isize => NUser json:"nuser";
        pub bms: Slice<UUserID> => BMs json:"moderators";
        pub reason: String => Reason json:"reason";
        pub read: bool => Read json:"read";
        pub total: isize => Total json:"total";
        pub last_post_time: Time8 => LastPostTime json:"last_post_time";

        pub update_time: Time8 => UpdateTime json:"update_time";

        pub vote_limit_logins: isize => VoteLimitLogins json:"vote_limit_logins";
        pub post_limit_logins: isize => PostLimitLogins json:"post_limit_logins";
        pub vote_limit_badpost: isize => VoteLimitBadpost json:"vote_limit_bad_post";
        pub post_limit_badpost: isize => PostLimitBadpost json:"post_limit_bad_post";

        pub n_vote: isize => NVote json:"vote";
        pub vote_closing_time: Time8 => VoteClosingTime json:"vtime";

        pub level: PERM => Level json:"level";
        /// perm-reload
        pub last_set_time: Time8 => LastSetTime json:"last_set_time";
        /// 看板連結的 bid
        pub post_expire: Bid => PostExpire json:"link_pttbid";
        pub post_type: Slice<String> => PostType json:"post_type";
        pub post_template: Slice<bool> => PostTemplate json:"post_tmpl";
        pub end_gamble_nano_ts: Time8 => EndGambleNanoTS json:"end_gamble";
        pub fast_recommend_pause: Time8 => FastRecommendPause json:"fast_recommend_pause";

        pub chess_country: ChessCode => ChessCountry json:"chesscountry";

        pub level_idx: LevelIdx => LevelIdx json:"level_idx,omitempty";

        pub gid: Bid => Gid json:"gid";
        pub bid: Bid => Bid json:"pttbid";

        pub idx: String => Idx json:"idx";

        pub token_user: UUserID => TokenUser json:"tokenuser";
    }
}

/// The fields that have another name in the database.
pub const BOARD_DETAIL_FIELD_MAP: [(&str, &str); 10] = [
    ("type", schema::BOARD_BOARD_TYPE_B),
    ("moderators", schema::BOARD_BMS_B),
    ("last_post_time", schema::BOARD_LAST_POST_TIME_B),
    ("update_time", schema::BOARD_UPDATE_NANO_TS_B),
    ("vtime", schema::BOARD_VOTE_CLOSING_TIME_B),
    ("last_set_time", schema::BOARD_LAST_SET_TIME_B),
    ("link_pttbid", schema::BOARD_POST_EXPIRE_B),
    ("end_gamble", schema::BOARD_END_GAMBLE_NANO_TS_B),
    ("fast_recommend_pause", schema::BOARD_FAST_RECOMMEND_PAUSE_B),
    ("gid", schema::BOARD_GID_B),
];

impl BoardDetail {
    pub fn new(b_db: &schema::BoardDetail, idx: &str, user_id: &UUserID) -> Self {
        BoardDetail {
            fboard_id: to_fboard_id(&b_db.bboard_id),
            brdname: b_db.brdname.clone(),
            title: b_db.title.clone(),
            brd_attr: b_db.brd_attr,
            board_type: b_db.board_type.clone(),
            category: b_db.category.clone(),
            bms: b_db.bms.clone(),
            total: b_db.total,
            last_post_time: b_db.last_post_time.to_time8(),
            n_user: b_db.n_user,

            update_time: b_db.update_time.to_time8(),

            vote_limit_logins: b_db.vote_limit_logins,
            post_limit_logins: b_db.post_limit_logins,
            vote_limit_badpost: b_db.vote_limit_badpost,
            post_limit_badpost: b_db.post_limit_badpost,

            n_vote: b_db.n_vote,
            vote_closing_time: b_db.vote_closing_time.to_time8(),

            level: b_db.level,
            last_set_time: b_db.last_set_time.to_time8(),
            post_expire: b_db.post_expire,
            post_type: b_db.post_type.clone(),
            post_template: b_db.post_template.clone(),
            end_gamble_nano_ts: b_db.end_gamble_nano_ts.to_time8(),
            fast_recommend_pause: b_db.fast_recommend_pause.to_time8(),

            chess_country: b_db.chess_country,

            gid: b_db.gid,
            bid: b_db.bid,

            idx: idx.to_string(),

            token_user: user_id.clone(),
            ..Default::default()
        }
    }
}
