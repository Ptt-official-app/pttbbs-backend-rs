use std::fs;

use super::FAVORITES_VERSION;
use crate::pttbbs::api::{GetFavoritesParams, GetFavoritesResult};
use crate::pttbbs::types::Time4;

pub fn get_favorites(_params: &GetFavoritesParams) -> GetFavoritesResult {
    let version = FAVORITES_VERSION.get();
    let (filename, mtime) = if version >= 1 {
        ("testcase/home2/t/testUser2/.fav", 1_234_567_892 + version)
    } else {
        ("testcase/home1/t/testUser2/.fav", 1_234_567_890)
    };
    GetFavoritesResult {
        mtime: Time4(mtime),
        content: fs::read(filename).ok().into(),
    }
}
