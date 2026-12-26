use super::utils::none_if_no_documents;
use super::*;
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::{BBoardID, UUserID};
use crate::pttbbs::ptttype::{BrdAttr, PERM};
use crate::{bson_m, go_struct};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BoardPermInfo {
        pub bboard_id: BBoardID => BBoardID bson: "bid";

        pub brdname: String => Brdname bson: "brdname";

        pub brd_attr: BrdAttr => BrdAttr bson: "flag";

        pub bms: Slice<UUserID> => BMs bson: "bms";

        pub level: PERM => Level bson: "perm";

        pub parent_id: BBoardID => ParentID bson: "parent";

        pub vote_limit_logins: isize => VoteLimitLogins bson: "vote_limit_logins";
        pub vote_limit_badpost: isize => VoteLimitBadpost bson: "vote_limit_bad_post";

        pub post_limit_logins: isize => PostLimitLogins bson: "post_limit_logins";
        pub post_limit_badpost: isize => PostLimitBadpost bson: "post_limit_bad_post";

        /// 18歲板
        pub is_over18: bool => IsOver18 bson: "is_over_18";

        /// use aggregate to periodically get the data
        pub n_user: isize => NUser bson: "nuser";
    }
}

pub async fn get_board_perm_info(board_id: &BBoardID) -> Result<Option<BoardPermInfo>> {
    let query = bson_m! { BOARD_BBOARD_ID_B => *board_id };
    let fields = get_fields::<Board, BoardPermInfo>();
    none_if_no_documents(BOARD_C.get().find_one(&query, Some(&fields)).await)
}
