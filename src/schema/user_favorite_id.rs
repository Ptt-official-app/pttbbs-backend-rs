use super::*;
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::UUserID;
use crate::pttbbs::ptt::fav::{FAVT_BOARD, FavT};
use crate::pttbbs::ptttype::Bid;
use crate::types::NanoTS;
use crate::{bson_m, go_struct};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct UserFavoriteID {
        pub user_id: UUserID => UserID bson: "user_id";
        pub double_buffer_idx: isize => DoubleBufferIdx bson: "dbuffer_idx";
        pub mtime: NanoTS => MTime bson: "mtime_nano_ts";

        pub level_idx: LevelIdx => LevelIdx bson: "level_idx";

        pub the_type: FavT => TheType bson: "the_type";
        pub the_id: isize => TheID bson: "the_id";
    }
}

pub async fn get_user_favorite_ids_by_pttbids(
    user_id: &UUserID,
    double_buffer_idx: isize,
    pttbids: &Slice<Bid>,
    mtime: NanoTS,
) -> Result<Slice<UserFavoriteID>> {
    let query = bson_m! {
        USER_FAVORITES_USER_ID_B => *user_id,
        USER_FAVORITES_DOUBLE_BUFFER_IDX_B => double_buffer_idx,
        USER_FAVORITES_MTIME_B => mtime,
        USER_FAVORITES_THE_TYPE_B => FAVT_BOARD,
        USER_FAVORITES_THE_ID_B => bson_m! { "$in" => *pttbids },
    };
    USER_FAVORITES_C.get().find(&query, 0, None, None).await
}
