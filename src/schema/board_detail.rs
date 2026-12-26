use super::board::{board_query, older_board};
use super::utils::{create_missing, none_if_no_documents};
use super::*;
use crate::db::UpdatePair;
use crate::go_struct;
use crate::gocompat::error::Result;
use crate::gocompat::{Map, Slice};
use crate::pttbbs::bbs::{self, BBoardID, UUserID};
use crate::pttbbs::ptttype::{Bid, BrdAttr, ChessCode, PERM};
use crate::pttbbs::types::{Time4, cstr_to_bytes};
use crate::types::{NanoTS, big5_to_utf8, time4_to_nano_ts};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BoardDetail {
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
    }
}

impl BoardDetail {
    /// Looks up the parent of the board. It stays empty when there is none.
    pub async fn new(b_b: &bbs::BoardDetail, update_nano_ts: NanoTS) -> Self {
        let post_type: Slice<String> = b_b
            .post_type
            .iter()
            .map(|each| big5_to_utf8(cstr_to_bytes(each)).trim().to_string())
            .collect();
        let post_type = if post_type.iter().all(String::is_empty) {
            DEFAULT_POST_TYPE.map(String::from).into_iter().collect()
        } else {
            post_type
        };

        // XXX hack for Gid == 1 (1 should be SYSOP)
        let parent_id = if b_b.gid == Bid(1) {
            BBoardID::default()
        } else {
            get_board_id_by_pttbid(b_b.gid).await.unwrap_or_default()
        };

        BoardDetail {
            bboard_id: b_b.bboard_id.clone(),
            brdname: b_b.brdname.clone(),
            title: big5_to_utf8(&b_b.real_title),
            brd_attr: b_b.brd_attr,
            board_type: big5_to_utf8(&b_b.board_type),
            category: big5_to_utf8(&b_b.board_class),
            bms: b_b.bm.clone(),
            total: b_b.total as isize,
            n_user: b_b.n_user as isize,

            last_post_time: time4_to_nano_ts(b_b.last_post_time),

            update_time: time4_to_nano_ts(b_b.b_update),

            vote_limit_logins: b_b.vote_limit_logins.into(),
            post_limit_logins: b_b.post_limit_logins.into(),
            vote_limit_badpost: b_b.vote_limit_badpost.into(),
            post_limit_badpost: b_b.post_limit_bad_post.into(),

            n_vote: b_b.b_vote.into(),
            vote_closing_time: time4_to_nano_ts(b_b.v_time),

            level: b_b.level,
            last_set_time: time4_to_nano_ts(b_b.perm_reload),
            post_expire: b_b.post_expire,
            post_type,
            post_template: b_b.post_type_template.clone(),
            end_gamble_nano_ts: time4_to_nano_ts(b_b.end_gamble),
            fast_recommend_pause: time4_to_nano_ts(Time4(b_b.fast_recommend_pause.into())),

            update_nano_ts,

            parent_id,
            gid: b_b.gid,
            bid: b_b.bid,
            idx_by_name: b_b.idx_by_name.clone(),
            idx_by_class: b_b.idx_by_class.clone(),

            chess_country: b_b.chess_country,
            ..Default::default()
        }
    }
}

pub async fn update_board_details(
    board_details: &[BoardDetail],
    update_nano_ts: NanoTS,
) -> Result<()> {
    if board_details.is_empty() {
        return Ok(());
    }

    let board_c = BOARD_C.get();
    let existing =
        create_missing(&board_c, board_details, |each| board_query(&each.bboard_id)).await?;
    if existing.is_empty() {
        return Ok(());
    }

    let updates: Vec<UpdatePair> = existing
        .into_iter()
        .map(|each| UpdatePair::new(&older_board(&each.bboard_id, update_nano_ts), each))
        .collect();
    board_c.bulk_update_one_only(&updates).await?;
    Ok(())
}

/// Without `fields`, all fields of `BoardDetail` are read.
pub async fn get_board_detail(
    bboard_id: &BBoardID,
    fields: Option<&Map<String, bool>>,
) -> Result<Option<BoardDetail>> {
    let query = board_query(bboard_id);
    let all_fields = get_fields::<Board, BoardDetail>();
    let fields = fields.unwrap_or(&all_fields);
    none_if_no_documents(BOARD_C.get().find_one(&query, Some(fields)).await)
}
