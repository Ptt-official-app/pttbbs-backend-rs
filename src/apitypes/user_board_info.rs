use crate::pttbbs::ptttype::BoardStatAttr;

/// What a user has to do with a board.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UserBoardInfo {
    pub read: bool,
    pub fav: bool,
    pub stat: BoardStatAttr,
}
