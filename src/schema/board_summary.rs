use super::board::{board_query, boards_of_class, older_board};
use super::utils::{create_missing, none_if_no_documents};
use super::*;
use crate::boardd;
use crate::db::UpdatePair;
use crate::go_struct;
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::{
    self, BBoardID, UUserID, serialize_board_idx_by_class_str, serialize_board_idx_by_name_str,
    to_bboard_id,
};
use crate::pttbbs::ptttype::{
    BRD_ALIGNEDCMT, BRD_ANGELANONYMOUS, BRD_ANONYMOUS, BRD_BM_MASK_CONTENT, BRD_COOLDOWN,
    BRD_DEFAULTANONYMOUS, BRD_GROUPBOARD, BRD_GUESTPOST, BRD_HIDE, BRD_IPLOGRECMD, BRD_NOBOO,
    BRD_NOCOUNT, BRD_NOCREDIT, BRD_NORECOMMEND, BRD_NOREPLY, BRD_NOSELFDELPOST, BRD_OVER18,
    BRD_POSTMASK, BRD_RESTRICTEDPOST, BRD_SYMBOLIC, BRD_VOTEBOARD, BRD_WARNEL, BSortBy, Bid,
    BrdAttr, to_fixed,
};
use crate::types::{NanoTS, big5_to_utf8, time4_to_nano_ts, utf8_to_big5};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BoardSummary {
        pub bboard_id: BBoardID => BBoardID bson: "bid";
        pub brdname: String => Brdname bson: "brdname";
        pub title: String => Title bson: "title";
        pub brd_attr: BrdAttr => BrdAttr bson: "flag";
        pub board_type: String => BoardType bson: "the_type";
        pub category: String => Category bson: "class";
        pub n_user: isize => NUser bson: "nuser";
        pub bms: Slice<UUserID> => BMs bson: "bms";
        /// total articles, 需要即時知道. 因為 read 頻率高. 並且跟 last-post-time-ts 一樣 write 頻率 << read 頻率
        pub total: isize => Total bson: "total";

        /// 需要即時知道來做板的已讀
        pub last_post_time: NanoTS => LastPostTime bson: "last_post_time_nano_ts";

        pub is_deleted: bool => IsDeleted bson: "deleted,omitempty";

        pub update_nano_ts: NanoTS => UpdateNanoTS bson: "update_nano_ts";

        pub parent_id: BBoardID => ParentID bson: "parent";

        pub gid: Bid => Gid bson: "pttgid";
        pub bid: Bid => Bid bson: "pttbid";
        pub idx_by_name: String => IdxByName bson: "pttidxname";
        pub idx_by_class: String => IdxByClass bson: "pttidxclass";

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
}

impl BoardSummary {
    /// Looks up the parent of the board. It stays empty when there is none.
    pub async fn new(b_b: &bbs::BoardSummary, update_nano_ts: NanoTS) -> Self {
        let parent_id = get_board_id_by_pttbid(b_b.gid).await.unwrap_or_default();
        let has = |perm: BrdAttr| b_b.brd_attr.has_perm(perm);

        BoardSummary {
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

            update_nano_ts,

            parent_id,

            gid: b_b.gid,
            bid: b_b.bid,
            idx_by_name: b_b.idx_by_name.clone(),
            idx_by_class: b_b.idx_by_class.clone(),

            is_over18: has(BRD_OVER18),
            is_over18_update_nano_ts: update_nano_ts,

            is_no_stats: has(BRD_NOCOUNT),
            is_group_board: has(BRD_GROUPBOARD),
            is_hide: has(BRD_HIDE),
            is_post_mask: has(BRD_POSTMASK),
            is_anonymous: has(BRD_ANONYMOUS),
            is_default_anonymous: has(BRD_DEFAULTANONYMOUS),
            is_no_credit: has(BRD_NOCREDIT),
            is_vote_board: has(BRD_VOTEBOARD),
            is_warn_eol: has(BRD_WARNEL),
            is_no_comment: has(BRD_NORECOMMEND),
            is_angel_anonymous: has(BRD_ANGELANONYMOUS),
            is_sym_link: has(BRD_SYMBOLIC),
            is_no_boo: has(BRD_NOBOO),
            is_board_member_only_post: has(BRD_RESTRICTEDPOST),
            is_guest_post: has(BRD_GUESTPOST),
            is_cooldown: has(BRD_COOLDOWN),
            is_ip_log_comment: has(BRD_IPLOGRECMD),
            is_no_reply: has(BRD_NOREPLY),
            is_aligned_comment: has(BRD_ALIGNEDCMT),
            is_no_self_del_post: has(BRD_NOSELFDELPOST),
            is_bm_mask_content: has(BRD_BM_MASK_CONTENT),
            ..Default::default()
        }
    }
}

/// `NewBoardSummaryFromPBBoard`: looks up the parent like [`BoardSummary::new`].
pub async fn new_board_summary_from_pb_board(
    b_b: &boardd::Board,
    update_nano_ts: NanoTS,
) -> BoardSummary {
    let bms = b_b.raw_moderators.split('/').map(str::trim);
    let bms = bms.filter(|each| !each.is_empty()).map(UUserID::from);

    let idx_by_name = serialize_board_idx_by_name_str(&b_b.name);
    let idx_by_class = serialize_board_idx_by_class_str(&utf8_to_big5(&b_b.bclass), &idx_by_name);

    let bid = Bid(b_b.bid as i32);
    let gid = Bid(b_b.parent as i32);
    let brd_attr = BrdAttr(b_b.attributes);
    let board_type = if brd_attr.has_perm(BRD_GROUPBOARD) {
        "Σ"
    } else {
        "◎"
    };

    BoardSummary {
        bboard_id: to_bboard_id(bid, &to_fixed(b_b.name.as_bytes())),
        brdname: b_b.name.clone(),
        title: b_b.title.clone(),
        brd_attr,
        category: b_b.bclass.clone(),
        bms: bms.collect(),
        total: b_b.num_posts as isize,
        n_user: b_b.num_users as isize,

        is_over18: brd_attr.has_perm(BRD_OVER18),
        is_over18_update_nano_ts: update_nano_ts,

        update_nano_ts,

        parent_id: get_board_id_by_pttbid(gid).await.unwrap_or_default(),
        gid,
        bid,
        idx_by_name,
        idx_by_class,

        board_type: board_type.to_string(),
        ..Default::default()
    }
}

/// `NewBoardSummaryFromPttWeb`: never fails, as in Go.
#[allow(clippy::too_many_arguments)] // The signature of Go.
pub fn new_board_summary_from_ptt_web(
    board_name: &str,
    board_title: &str,
    board_type: &str,
    board_class: &str,
    n_user: isize,
    total: isize,
    last_post_time: NanoTS,
    is_over18: bool,
    is_over18_update_nano_ts: NanoTS,
    update_nano_ts: NanoTS,
) -> Result<BoardSummary> {
    Ok(BoardSummary {
        bboard_id: board_name.into(),
        brdname: board_name.to_string(),
        title: board_title.to_string(),
        board_type: board_type.to_string(),
        category: board_class.to_string(),

        n_user,
        total,
        last_post_time,

        is_popular: true,
        is_over18,
        is_over18_update_nano_ts,

        update_nano_ts,
        ..Default::default()
    })
}

pub async fn update_board_summaries(
    board_summaries: &[BoardSummary],
    update_nano_ts: NanoTS,
) -> Result<()> {
    if board_summaries.is_empty() {
        return Ok(());
    }

    let board_c = BOARD_C.get();
    let existing = create_missing(&board_c, board_summaries, |each| {
        board_query(&each.bboard_id)
    })
    .await?;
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

pub async fn get_board_summary(bboard_id: &BBoardID) -> Result<Option<BoardSummary>> {
    let query = board_query(bboard_id);
    let fields = get_fields::<Board, BoardSummary>();
    none_if_no_documents(BOARD_C.get().find_one(&query, Some(&fields)).await)
}

pub async fn get_board_summaries_by_cls_id(
    cls_id: Bid,
    start_idx: &str,
    is_asc: bool,
    limit: isize,
    sort_by: BSortBy,
) -> Result<Slice<BoardSummary>> {
    let (query, sort_opts) = boards_of_class(cls_id, start_idx, is_asc, sort_by);
    let fields = get_fields::<Board, BoardSummary>();
    let board_c = BOARD_C.get();
    board_c
        .find(&query, limit as i64, Some(&fields), Some(sort_opts))
        .await
}
