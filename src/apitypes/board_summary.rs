use super::*;
use crate::go_struct;
use crate::gocompat::Slice;
use crate::pttbbs::bbs::UUserID;
use crate::pttbbs::ptt::fav::{FAVT_BOARD, FAVT_FOLDER, FAVT_LINE};
use crate::pttbbs::ptttype::{BRD_GROUPBOARD, Bid, BoardStatAttr, BrdAttr, NBRD_FOLDER, NBRD_LINE};
use crate::schema::{self, LevelIdx, set_level_idx};
use crate::types::Time8;

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BoardSummary {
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
        pub fav: bool => Fav json:"fav";
        pub total: isize => Total json:"total";
        pub last_post_time: Time8 => LastPostTime json:"last_post_time";

        pub stat_attr: BoardStatAttr => StatAttr json:"stat_attr,omitzero";
        /// sub-level-idx for folder, "" if type is line or board.
        pub level_idx: LevelIdx => LevelIdx json:"level_idx,omitempty";

        pub url: String => URL json:"url,omitempty";

        pub gid: Bid => Gid json:"gid";
        pub bid: Bid => Bid json:"pttbid";

        pub idx: String => Idx json:"idx,omitempty";

        pub token_user: UUserID => TokenUser json:"tokenuser,omitempty";

        /// 熱門板
        pub is_popular: bool => IsPopular json:"is_popular,omitzero";
        /// 18歲板
        pub is_over18: bool => IsOver18 json:"is_over_18";

        /// 不列入統計
        pub is_no_stats: bool => IsNoStats json:"is_no_stats,omitzero";
        /// 群組板
        pub is_group_board: bool => IsGroupBoard json:"is_group_board,omitzero";
        /// 隱板
        pub is_hide: bool => IsHide json:"is_hide,omitzero";
        /// 限制發表或是閱讀
        pub is_post_mask: bool => IsPostMask json:"is_post_mask,omitzero";
        /// 匿名板
        pub is_anonymous: bool => IsAnonymous json:"is_anony,omitzero";
        /// 預設匿名板
        pub is_default_anonymous: bool => IsDefaultAnonymous json:"is_default_anony,omitzero";
        /// 發文無獎勵板
        pub is_no_credit: bool => IsNoCredit json:"is_no_credit,omitzero";
        /// 連署機看板
        pub is_vote_board: bool => IsVoteBoard json:"is_vote_board,omitzero";
        /// 已警告要廢除
        pub is_warn_eol: bool => IsWarnEOL json:"is_warn_eol,omitzero";
        /// 不可推文
        pub is_no_comment: bool => IsNoComment json:"is_no_comment,omitzero";
        /// 小天使可匿名
        pub is_angel_anonymous: bool => IsAngelAnonymous json:"is_angel_anony,omitzero";
        /// 文章是 sym-link (AllPost/HiddenAllPost)
        pub is_sym_link: bool => IsSymLink json:"is_sym_link,omitzero";
        /// 不可噓文
        pub is_no_boo: bool => IsNoBoo json:"is_no_boo,omitzero";
        /// 板友才可以發文
        pub is_board_member_only_post: bool => IsBoardMemberOnlyPost
            json:"is_board_member_only_post,omitzero";
        /// guest 可發文
        pub is_guest_post: bool => IsGuestPost json:"is_guest_post,omitzero";
        /// 靜
        pub is_cooldown: bool => IsCooldown json:"is_cooldown,omitzero";
        /// 推文記錄 IP
        pub is_ip_log_comment: bool => IsIPLogComment json:"is_ip_log_comment,omitzero";
        /// 不可回文
        pub is_no_reply: bool => IsNoReply json:"is_no_reply,omitzero";
        /// 對齊式推文
        pub is_aligned_comment: bool => IsAlignedComment json:"is_aligned_comment,omitzero";
        /// 不可以自己刪文
        pub is_no_self_del_post: bool => IsNoSelfDelPost json:"is_no_self_del_post,omitzero";
        /// 允許板主刪除特定文字
        pub is_bm_mask_content: bool => IsBMMaskContent json:"is_bm_mask_content,omitzero";
    }
}

/// The frontend expects a list, also when there is nothing in it.
fn no_bms() -> Slice<UUserID> {
    Vec::new().into()
}

impl BoardSummary {
    pub fn new(
        b_db: &schema::BoardSummary,
        idx: &str,
        user_board_info: &UserBoardInfo,
        user_id: &UUserID,
    ) -> Self {
        let fboard_id = to_fboard_id(&b_db.bboard_id);

        let url = if b_db.brd_attr.has_perm(BRD_GROUPBOARD) {
            // XXX api.LOAD_CLASS_BOARDS_R
            format!("/cls/{}", b_db.bid.0)
        } else {
            // XXX api.LOAD_GENERAL_ARTICLES_R
            format!("/board/{fboard_id}/articles")
        };

        BoardSummary {
            fboard_id,
            brdname: b_db.brdname.clone(),
            title: b_db.title.clone(),
            brd_attr: b_db.brd_attr,
            board_type: b_db.board_type.clone(),
            category: b_db.category.clone(),
            bms: if b_db.bms.is_nil() {
                no_bms()
            } else {
                b_db.bms.clone()
            },
            total: b_db.total,
            last_post_time: b_db.last_post_time.to_time8(),
            n_user: b_db.n_user,

            gid: b_db.gid,
            bid: b_db.bid,

            idx: idx.to_string(),

            stat_attr: user_board_info.stat,
            read: user_board_info.read,
            fav: user_board_info.fav,

            url,

            token_user: user_id.clone(),

            is_popular: b_db.is_popular,
            is_over18: b_db.is_over18,

            is_no_stats: b_db.is_no_stats,
            is_group_board: b_db.is_group_board,
            is_hide: b_db.is_hide,
            is_post_mask: b_db.is_post_mask,
            is_anonymous: b_db.is_anonymous,
            is_default_anonymous: b_db.is_default_anonymous,
            is_no_credit: b_db.is_no_credit,
            is_vote_board: b_db.is_vote_board,
            is_warn_eol: b_db.is_warn_eol,
            is_no_comment: b_db.is_no_comment,
            is_angel_anonymous: b_db.is_angel_anonymous,
            is_sym_link: b_db.is_sym_link,
            is_no_boo: b_db.is_no_boo,
            is_board_member_only_post: b_db.is_board_member_only_post,
            is_guest_post: b_db.is_guest_post,
            is_cooldown: b_db.is_cooldown,
            is_ip_log_comment: b_db.is_ip_log_comment,
            is_no_reply: b_db.is_no_reply,
            is_aligned_comment: b_db.is_aligned_comment,
            is_no_self_del_post: b_db.is_no_self_del_post,
            is_bm_mask_content: b_db.is_bm_mask_content,
            ..Default::default()
        }
    }

    /// `NewBoardSummaryFromUserFavorites`: `board` is only used for a favorite board. None for one
    /// without it, and for an unknown type of favorite.
    pub fn from_user_favorites(
        user_id: &UUserID,
        uf_db: &schema::UserFavorites,
        board: Option<(&schema::BoardSummary, &UserBoardInfo)>,
    ) -> Option<Self> {
        let idx = uf_db.idx.to_string();

        match uf_db.the_type {
            FAVT_LINE => Some(BoardSummary {
                stat_attr: NBRD_LINE,
                idx,
                bms: no_bms(),

                token_user: user_id.clone(),
                ..Default::default()
            }),
            FAVT_FOLDER => {
                // XXX api.LOAD_FAVORITE_BOARDS_R
                let level_idx = set_level_idx(&uf_db.level_idx, uf_db.idx);
                Some(BoardSummary {
                    title: uf_db.folder_title.clone(),

                    stat_attr: NBRD_FOLDER,
                    idx,
                    url: format!("/user/{user_id}/favorites?level_idx={level_idx}"),
                    level_idx,
                    bms: no_bms(),

                    token_user: user_id.clone(),
                    ..Default::default()
                })
            }
            FAVT_BOARD => {
                let (b_db, user_board_info) = board?;
                Some(BoardSummary::new(b_db, &idx, user_board_info, user_id))
            }
            _ => None,
        }
    }
}
