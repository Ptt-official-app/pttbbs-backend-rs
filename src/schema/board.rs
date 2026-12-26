use mongodb::bson::{Bson, Document, doc};

use super::utils::{not_exists, updated_before};
use super::*;
use crate::db::M;
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::{BBoardID, UUserID};
use crate::pttbbs::ptttype::{
    BSORT_BY_CLASS, BSORT_BY_NAME, BSortBy, Bid, BrdAttr, ChessCode, PERM,
};
use crate::types::NanoTS;
use crate::{bson_m, go_struct};

pub static BOARD_C: CollectionSlot = CollectionSlot::new();

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct Board {
        pub version: isize => Version bson: "version";
        pub bboard_id: BBoardID => BBoardID bson: "bid";
        pub brdname: String => Brdname bson: "brdname";
        pub title: String => Title bson: "title";
        pub brd_attr: BrdAttr => BrdAttr bson: "flag";
        pub board_type: String => BoardType bson: "the_type";
        pub category: String => Category bson: "class";
        /// use aggregate to periodically get the data
        pub n_user: isize => NUser bson: "nuser";
        pub bms: Slice<UUserID> => BMs bson: "bms";
        /// total articles, 需要即時知道. 因為 read 頻率高. 並且跟 last-post-time-ts 一樣 write 頻率 << read 頻率
        pub total: isize => Total bson: "total";

        /// 需要即時知道來做板的已讀
        pub last_post_time: NanoTS => LastPostTime bson: "last_post_time_nano_ts";

        /// show 進板畫面, 目前只有 INT_MAX - 1 或 0
        pub update_time: NanoTS => UpdateTime bson: "update_time_nano_ts";

        pub vote_limit_logins: isize => VoteLimitLogins bson: "vote_limit_logins";
        pub post_limit_logins: isize => PostLimitLogins bson: "post_limit_logins";
        pub vote_limit_badpost: isize => VoteLimitBadpost bson: "vote_limit_bad_post";
        pub post_limit_badpost: isize => PostLimitBadpost bson: "post_limit_bad_post";

        pub parent_id: BBoardID => ParentID bson: "parent";

        /// use db-count to get current #vote
        pub n_vote: isize => NVote bson: "vote";
        pub vote_closing_time: NanoTS => VoteClosingTime bson: "vtime_nano_ts";

        pub level: PERM => Level bson: "perm";
        /// perm-reload
        pub last_set_time: NanoTS => LastSetTime bson: "last_set_time_nano_ts";
        /// 看板連結的 bid
        pub post_expire: Bid => PostExpire bson: "post_expire";
        pub post_type: Slice<String> => PostType bson: "post_type";
        pub post_template: Slice<bool> => PostTemplate bson: "post_tmpl";
        pub end_gamble_nano_ts: NanoTS => EndGambleNanoTS bson: "end_gamble_nano_ts";
        pub fast_recommend_pause: NanoTS => FastRecommendPause bson: "fast_recommend_pause_nano_ts";

        pub is_deleted: bool => IsDeleted bson: "deleted,omitempty";

        pub update_nano_ts: NanoTS => UpdateNanoTS bson: "update_nano_ts";

        pub gid: Bid => Gid bson: "pttgid";
        pub bid: Bid => Bid bson: "pttbid";
        pub idx_by_name: String => IdxByName bson: "pttidxname";
        pub idx_by_class: String => IdxByClass bson: "pttidxclass";

        pub chess_country: ChessCode => ChessCountry bson: "chesscountry";

        pub is_popular: bool => IsPopular bson: "is_popular";
        /// 18歲板
        pub is_over18: bool => IsOver18 bson: "is_over_18";

        pub is_over18_update_nano_ts: NanoTS => IsOver18UpdateNanoTS
            bson: "is_over_18_update_nano_ts";

        /// 不列入統計
        pub is_no_stats: bool => IsNoStats bson: "is_no_stats";
        /// 群組板
        pub is_group_board: bool => IsGroupBoard bson: "is_group_board";
        /// 隱板
        pub is_hide: bool => IsHide bson: "is_hide";
        /// 限制發表或是閱讀
        pub is_post_mask: bool => IsPostMask bson: "is_post_mask";
        /// 匿名板
        pub is_anonymous: bool => IsAnonymous bson: "is_anony";
        /// 預設匿名板
        pub is_default_anonymous: bool => IsDefaultAnonymous bson: "is_default_anony";
        /// 發文無獎勵板
        pub is_no_credit: bool => IsNoCredit bson: "is_no_credit";
        /// 連署機看板
        pub is_vote_board: bool => IsVoteBoard bson: "is_vote_board";
        /// 已警告要廢除
        pub is_warn_eol: bool => IsWarnEOL bson: "is_warn_eol";
        /// 不可推文
        pub is_no_comment: bool => IsNoComment bson: "is_no_comment";
        /// 小天使可匿名
        pub is_angel_anonymous: bool => IsAngelAnonymous bson: "is_angel_anony";
        /// 文章是 sym-link (AllPost/HiddenAllPost)
        pub is_sym_link: bool => IsSymLink bson: "is_sym_link";
        /// 不可噓文
        pub is_no_boo: bool => IsNoBoo bson: "is_no_boo";
        /// 板友才可以發文
        pub is_board_member_only_post: bool => IsBoardMemberOnlyPost
            bson: "is_board_member_only_post";
        /// guest 可發文
        pub is_guest_post: bool => IsGuestPost bson: "is_guest_post";
        /// 靜
        pub is_cooldown: bool => IsCooldown bson: "is_cooldown";
        /// 推文記錄 IP
        pub is_ip_log_comment: bool => IsIPLogComment bson: "is_ip_log_comment";
        /// 不可回文
        pub is_no_reply: bool => IsNoReply bson: "is_no_reply";
        /// 對齊式推文
        pub is_aligned_comment: bool => IsAlignedComment bson: "is_aligned_comment";
        /// 不可以自己刪文
        pub is_no_self_del_post: bool => IsNoSelfDelPost bson: "is_no_self_del_post";
        /// 允許板主刪除特定文字
        pub is_bm_mask_content: bool => IsBMMaskContent bson: "is_bm_mask_content";

        /// lemmy id
        pub lemmy_id: isize => LemmyID bson: "lemmy_id";
        pub lemmy_update_ns: NanoTS => LemmyUpdateNS bson: "lemmy_update_ns";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct BoardQuery {
        pub bboard_id: BBoardID => BBoardID bson: "bid";

        pub is_deleted: Bson => IsDeleted bson: "deleted,omitempty";
    }
}

pub const BOARD_BBOARD_ID_B: &str = "bid";
pub const BOARD_BRDNAME_B: &str = "brdname";
pub const BOARD_TITLE_B: &str = "title";
pub const BOARD_BRD_ATTR_B: &str = "flag";
pub const BOARD_BOARD_TYPE_B: &str = "the_type";
pub const BOARD_CATEGORY_B: &str = "class";
pub const BOARD_NUSER_B: &str = "nuser";
pub const BOARD_BMS_B: &str = "bms";
pub const BOARD_TOTAL_B: &str = "total";
pub const BOARD_LAST_POST_TIME_B: &str = "last_post_time_nano_ts";
pub const BOARD_UDPATE_TIME_B: &str = "update_time_nano_ts";

pub const BOARD_VOTE_LIMIT_LOGINS_B: &str = "vote_limit_logins";
pub const BOARD_POST_LIMIT_LOGINS_B: &str = "post_limit_logins";
pub const BOARD_VOTE_LIMIT_BADPOST_B: &str = "vote_limit_bad_post";
pub const BOARD_POST_LIMIT_BADPOST_B: &str = "post_limit_bad_post";

pub const BOARD_PARENT_B: &str = "";

pub const BOARD_NVOTE_B: &str = "vote";
pub const BOARD_VOTE_CLOSING_TIME_B: &str = "vtime_nano_ts";

pub const BOARD_LEVEL_B: &str = "perm";
pub const BOARD_LAST_SET_TIME_B: &str = "last_set_time_nano_ts";
pub const BOARD_POST_EXPIRE_B: &str = "post_expire";
pub const BOARD_END_GAMBLE_NANO_TS_B: &str = "end_gamble_nano_ts";
pub const BOARD_POST_TYPE_B: &str = "post_type";
pub const BOARD_POST_TEMPLATE_B: &str = "post_tmpl";
pub const BOARD_FAST_RECOMMEND_PAUSE_B: &str = "fast_recommend_pause_nano_ts";
pub const BOARD_IS_DELETED_B: &str = "deleted";
pub const BOARD_UPDATE_NANO_TS_B: &str = "update_nano_ts";

pub const BOARD_GID_B: &str = "pttgid";
pub const BOARD_BID_B: &str = "pttbid";
pub const BOARD_IDX_BY_NAME_B: &str = "pttidxname";
pub const BOARD_IDX_BY_CLASS_B: &str = "pttidxclass";

pub const BOARD_CHESS_COUNTRY_B: &str = "chesscountry";

pub const BOARD_IS_POPULAR_B: &str = "is_popular";
pub const BOARD_IS_OVER18_B: &str = "is_over_18";

pub const BOARD_IS_NO_STATS_B: &str = "is_no_stats";
pub const BOARD_IS_GROUP_BOARD_B: &str = "is_group_board";
pub const BOARD_IS_HIDE_B: &str = "is_hide";
pub const BOARD_IS_POST_MASK_B: &str = "is_post_mask";
pub const BOARD_IS_ANONYMOUS_B: &str = "is_anony";
pub const BOARD_IS_DEFAULT_ANONYMOUS_B: &str = "is_default_anony";
pub const BOARD_IS_NO_CREDIT_B: &str = "is_no_credit";
pub const BOARD_IS_VOTE_BOARD_B: &str = "is_vote_board";
pub const BOARD_IS_WARN_EOL_B: &str = "is_warn_eol";
pub const BOARD_IS_NO_COMMENT_B: &str = "is_no_comment";
pub const BOARD_IS_ANGEL_ANONYMOUS_B: &str = "is_angel_anony";
pub const BOARD_IS_SYM_LINK_B: &str = "is_sym_link";
pub const BOARD_IS_NO_BOO_B: &str = "is_no_boo";
pub const BOARD_IS_BOARD_MEMBER_ONLY_POST_B: &str = "is_board_member_only_post";
pub const BOARD_IS_GUEST_POST_B: &str = "is_guest_post";
pub const BOARD_IS_COOLDOWN_B: &str = "is_cooldown";
pub const BOARD_IS_IP_LOG_COMMENT_B: &str = "is_ip_log_comment";
pub const BOARD_IS_NO_REPLY_B: &str = "is_no_reply";
pub const BOARD_IS_ALIGNED_COMMENT_B: &str = "is_aligned_comment";
pub const BOARD_IS_NO_SELF_DEL_POST_B: &str = "is_no_self_del_post";
pub const BOARD_IS_BM_MASK_CONTENT_B: &str = "is_bm_mask_content";

pub const BOARD_LEMMY_ID: &str = "lemmy_id";
pub const BOARD_LEMMY_UPDATE_NS: &str = "lemmy_update_ns";

pub(super) fn assert_board_fields() -> Result<()> {
    assert_fields::<Board, BoardQuery>()?;
    assert_fields::<Board, BoardSummary>()?;
    assert_fields::<Board, BoardDetail>()?;
    assert_fields::<Board, BoardID>()?;
    assert_fields::<Board, BoardBid>()?;
    assert_fields::<Board, BoardPermInfo>()?;
    assert_fields::<Board, BoardIsPopular>()?;
    assert_fields::<Board, BoardLemmyInfo>()
}

/// `BoardQuery` of a board that may be deleted.
pub(super) fn board_query(bboard_id: &BBoardID) -> BoardQuery {
    BoardQuery {
        bboard_id: bboard_id.clone(),
        ..Default::default()
    }
}

/// The boards `update_board_summaries` and `update_board_details` may change.
pub(super) fn older_board(bboard_id: &BBoardID, update_nano_ts: NanoTS) -> M {
    let not_deleted = bson_m! {
        BOARD_BBOARD_ID_B => *bboard_id,
        BOARD_IS_DELETED_B => not_exists(),
    };
    updated_before(&not_deleted, BOARD_UPDATE_NANO_TS_B, update_nano_ts)
}

/// The query and the order of the boards of a class.
pub(super) fn boards_of_class(
    cls_id: Bid,
    start_idx: &str,
    is_asc: bool,
    sort_by: BSortBy,
) -> (M, Document) {
    let idx = match sort_by {
        BSORT_BY_NAME => BOARD_IDX_BY_NAME_B,
        BSORT_BY_CLASS => BOARD_IDX_BY_CLASS_B,
        _ => "",
    };
    let mut query = bson_m! {
        BOARD_GID_B => cls_id,
        BOARD_IS_DELETED_B => not_exists(),
    };
    if !start_idx.is_empty() {
        let the_dir = if is_asc { "$gte" } else { "$lte" };
        query.set(idx, &bson_m! { the_dir => start_idx.to_string() });
    }
    (query, doc! { idx: if is_asc { 1 } else { -1 } })
}
