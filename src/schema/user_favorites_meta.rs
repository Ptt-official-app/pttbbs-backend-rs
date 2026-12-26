use super::utils::none_if_no_documents;
use super::*;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::UUserID;
use crate::types::NanoTS;
use crate::{bson_m, go_struct};

pub static USER_FAVORITES_META_C: CollectionSlot = CollectionSlot::new();

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct UserFavoritesMeta {
        pub user_id: UUserID => UserID bson: "user_id";
        pub double_buffer_idx: isize => DoubleBufferIdx bson: "db_idx";
        pub update_nano_ts: NanoTS => UpdateNanoTS bson: "update_nano_ts";
        pub mtime: NanoTS => MTime bson: "mtime_nano_ts";
        pub folder_meta: FolderMeta => FolderMeta bson: "folder_meta";
    }
}

pub const USER_FAVORITES_META_USER_ID_B: &str = "user_id";
pub const USER_FAVORITES_META_DOUBLE_BUFFER_IDX_B: &str = "db_idx";
pub const USER_FAVORITES_META_UPDATE_NANO_TS_B: &str = "update_nano_ts";
pub const USER_FAVORITES_META_MTIME_B: &str = "mtime_nano_ts";
pub const USER_FAVORITES_META_FAV_NUM_B: &str = "";

pub(super) fn assert_user_favorites_meta() -> Result<()> {
    assert_fields::<UserFavoritesMeta, UserFavoritesMetaSummary>()
}

pub async fn get_user_favorites_meta(user_id: &UUserID) -> Result<Option<UserFavoritesMeta>> {
    let query = bson_m! { USER_FAVORITES_META_USER_ID_B => *user_id };
    none_if_no_documents(USER_FAVORITES_META_C.get().find_one(&query, None).await)
}

/// Err: `ERR_NO_MATCH` if the stored meta is not older than `meta`.
pub async fn update_user_favorites_meta(meta: &UserFavoritesMeta) -> Result<()> {
    let user_favorites_meta_c = USER_FAVORITES_META_C.get();
    let query = bson_m! { USER_FAVORITES_META_USER_ID_B => meta.user_id };
    let r = user_favorites_meta_c.create_only(&query, meta).await?;
    if r.upserted_count > 0 {
        return Ok(());
    }

    let older = query.with(
        USER_FAVORITES_META_MTIME_B,
        &bson_m! { "$lt" => meta.mtime },
    );
    let r = user_favorites_meta_c.update_one_only(&older, meta).await?;
    if r.matched_count == 0 {
        return Err(ERR_NO_MATCH);
    }
    Ok(())
}
