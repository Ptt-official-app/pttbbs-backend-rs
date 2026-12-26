use super::*;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::UUserID;
use crate::types::NanoTS;
use crate::{bson_m, go_struct};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct UserFavoritesMetaSummary {
        pub user_id: UUserID => UserID bson: "user_id";
        pub double_buffer_idx: isize => DoubleBufferIdx bson: "db_idx";
        pub mtime: NanoTS => MTime bson: "mtime_nano_ts";
    }
}

pub async fn get_user_favorites_meta_summary(
    user_id: &UUserID,
) -> Result<UserFavoritesMetaSummary> {
    let query = bson_m! { USER_FAVORITES_META_USER_ID_B => *user_id };
    let fields = get_fields::<UserFavoritesMeta, UserFavoritesMetaSummary>();
    USER_FAVORITES_META_C
        .get()
        .find_one(&query, Some(&fields))
        .await
}
