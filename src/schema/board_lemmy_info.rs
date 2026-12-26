use super::board::board_query;
use super::utils::none_if_no_documents;
use super::*;
use crate::go_struct;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::BBoardID;
use crate::types::NanoTS;

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BoardLemmyInfo {
        pub bboard_id: BBoardID => BBoardID bson: "bid";

        /// lemmy id.
        pub lemmy_id: isize => LemmyID bson: "lemmy_id";
        pub lemmy_update_ns: NanoTS => LemmyUpdateNS bson: "lemmy_update_ns";
    }
}

pub async fn get_board_lemmy_info(bboard_id: &BBoardID) -> Result<Option<BoardLemmyInfo>> {
    let query = board_query(bboard_id);
    let fields = get_fields::<Board, BoardLemmyInfo>();
    none_if_no_documents(BOARD_C.get().find_one(&query, Some(&fields)).await)
}
