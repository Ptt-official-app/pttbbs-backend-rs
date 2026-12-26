use crate::gocompat::Map;
use crate::pttbbs::api::{IsBoardsValidUserParams, IsBoardsValidUserResult};
use crate::pttbbs::bbs::BBoardID;

pub fn is_boards_valid_user(_params: &IsBoardsValidUserParams) -> IsBoardsValidUserResult {
    IsBoardsValidUserResult {
        is_valid: Map::from_iter([
            (BBoardID::from("1_test1"), true),
            (BBoardID::from("2_test2"), true),
            (BBoardID::from("10_WhoAmI"), true),
        ]),
    }
}
