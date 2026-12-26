use crate::gocompat::error::Result;
use crate::pttbbs::bbs::BBoardID;
use crate::schema::get_board_id;
use crate::{go_newtype, go_string_type};

go_newtype! {
    /// The id of a board for the frontend: its name.
    #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct FBoardID(pub String);
}
go_string_type!(FBoardID);

/// Panics on an invalid board id, as Go does: it ends as the same status 500.
pub fn to_fboard_id(board_id: &BBoardID) -> FBoardID {
    FBoardID(board_id.to_brdname())
}

impl FBoardID {
    pub async fn to_bboard_id(&self) -> Result<BBoardID> {
        get_board_id(&self.0).await
    }
}
