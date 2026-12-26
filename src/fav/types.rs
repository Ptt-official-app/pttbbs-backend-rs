use super::Fav;
use crate::pttbbs::ptt::fav::{Favh, Fid, Lid};
use crate::pttbbs::ptttype::Bid;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FavLine {
    pub lid: Lid,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FavFolder {
    pub fid: Fid,
    pub title: String,
    pub this_folder: Option<Box<Fav>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FavBoard {
    pub bid: Bid,
    /// Unused.
    pub last_visit: i32,
    pub attr: Favh,
}
