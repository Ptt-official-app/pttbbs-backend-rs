use std::cmp::Reverse;

use mongodb::bson::doc;

use super::utils::create_missing;
use super::*;
use crate::db::UpdatePair;
use crate::fav::{Fav, FavBoard, FavFolder, FavLine, FavType, Fp};
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::UUserID;
use crate::pttbbs::ptt::fav::{FAVT_BOARD, FAVT_FOLDER, FAVT_LINE, FavT, Favh, Fid, Lid};
use crate::pttbbs::ptttype::Bid;
use crate::types::NanoTS;
use crate::{bson_m, go_newtype, go_string_type, go_struct};

pub static USER_FAVORITES_C: CollectionSlot = CollectionSlot::new();

pub const N_USER_FAVORITES_DOUBLE_BUFFER: isize = 2;

go_newtype! {
    /// The folders around a favorite, such as `:2:0`. Empty outside of folders.
    #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct LevelIdx(pub String);
}
go_string_type!(LevelIdx);

pub fn set_level_idx(prefix: &LevelIdx, idx: isize) -> LevelIdx {
    LevelIdx(format!("{prefix}:{idx}"))
}

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct UserFavorites {
        pub user_id: UUserID => UserID bson: "user_id";
        pub double_buffer_idx: isize => DoubleBufferIdx bson: "dbuffer_idx";
        pub fav_idx: isize => FavIdx bson: "fav_idx";
        pub level_idx: LevelIdx => LevelIdx bson: "level_idx";
        pub idx: isize => Idx bson: "idx";
        pub update_nano_ts: NanoTS => UpdateNanoTS bson: "update_nano_ts";
        pub mtime: NanoTS => MTime bson: "mtime_nano_ts";

        pub the_type: FavT => TheType bson: "the_type";
        pub attr: Favh => Attr bson: "attr";
        pub the_id: isize => TheID bson: "the_id";

        /// for folder
        pub folder_title: String => FolderTitle bson: "folder_title";
        pub folder_meta: Option<FolderMeta> => FolderMeta bson: "folder_meta";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct FolderMeta {
        pub fav_num: isize => FavNum bson: "fav_num";
        pub n_boards: isize => NBoards bson: "n_boards";
        pub n_lines: isize => NLines bson: "n_lines";
        pub n_folders: isize => NFolders bson: "n_folders";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct UserFavoritesQuery {
        pub user_id: UUserID => UserID bson: "user_id";
        pub double_buffer_idx: isize => DoubleBufferIdx bson: "dbuffer_idx";
        pub fav_idx: isize => FavIdx bson: "fav_idx";
    }
}

pub const USER_FAVORITES_USER_ID_B: &str = "user_id";
pub const USER_FAVORITES_DOUBLE_BUFFER_IDX_B: &str = "dbuffer_idx";
pub const USER_FAVORITES_FAV_IDX_B: &str = "fav_idx";
pub const USER_FAVORITES_LEVEL_IDX_B: &str = "level_idx";
pub const USER_FAVORITES_IDX_B: &str = "idx";
pub const USER_FAVORITES_UPDATE_NANO_TS_B: &str = "update_nano_ts";
pub const USER_FAVORITES_MTIME_B: &str = "mtime_nano_ts";

pub const USER_FAVORITES_THE_TYPE_B: &str = "the_type";
pub const USER_FAVORITES_ATTR_B: &str = "attr";
pub const USER_FAVORITES_THE_ID_B: &str = "the_id";
pub const USER_FAVORITES_FOLDER_TITLE_B: &str = "folder_title";

pub(super) fn assert_user_favorites() -> Result<()> {
    assert_fields::<UserFavorites, UserFavoritesQuery>()?;
    assert_fields::<UserFavorites, UserFavoriteID>()
}

pub async fn get_all_user_favorites(
    user_id: &UUserID,
    double_buffer_idx: isize,
    mtime: NanoTS,
) -> Result<Slice<UserFavorites>> {
    let query = bson_m! {
        USER_FAVORITES_USER_ID_B => *user_id,
        USER_FAVORITES_DOUBLE_BUFFER_IDX_B => double_buffer_idx,
        USER_FAVORITES_MTIME_B => mtime,
    };
    let sort_opts = doc! { USER_FAVORITES_FAV_IDX_B: 1 };
    let user_favorites_c = USER_FAVORITES_C.get();
    user_favorites_c
        .find(&query, 0, None, Some(sort_opts))
        .await
}

pub async fn get_user_favorites(
    user_id: &UUserID,
    double_buffer_idx: isize,
    level_idx: &LevelIdx,
    start_idx: isize,
    ascending: bool,
    limit: isize,
    mtime: NanoTS,
) -> Result<Slice<UserFavorites>> {
    let the_dir = if ascending { "$gte" } else { "$lte" };
    let query = bson_m! {
        USER_FAVORITES_USER_ID_B => *user_id,
        USER_FAVORITES_DOUBLE_BUFFER_IDX_B => double_buffer_idx,
        USER_FAVORITES_LEVEL_IDX_B => *level_idx,
        USER_FAVORITES_IDX_B => bson_m! { the_dir => start_idx },
        USER_FAVORITES_MTIME_B => mtime,
    };
    let sort_opts = doc! { USER_FAVORITES_IDX_B: if ascending { 1 } else { -1 } };
    let user_favorites_c = USER_FAVORITES_C.get();
    let mut user_favorites = user_favorites_c
        .find(&query, limit as i64, None, Some(sort_opts))
        .await?;
    sort_user_favorites_by_fav_idx(&mut user_favorites, ascending);
    Ok(user_favorites)
}

/// Go ignores the update time too: only `mtime` decides which records are older.
pub async fn update_user_favorites(
    user_id: &UUserID,
    double_buffer_idx: isize,
    user_favorites: &[UserFavorites],
    mtime: NanoTS,
    _update_nano_ts: NanoTS,
) -> Result<()> {
    if user_favorites.is_empty() {
        return Ok(());
    }

    let user_favorites_c = USER_FAVORITES_C.get();
    let existing = create_missing(&user_favorites_c, user_favorites, |each| {
        UserFavoritesQuery {
            user_id: user_id.clone(),
            double_buffer_idx,
            fav_idx: each.fav_idx,
        }
    })
    .await?;
    if existing.is_empty() {
        return Ok(());
    }

    let updates: Vec<UpdatePair> = existing
        .into_iter()
        .map(|each| {
            let older = bson_m! {
                USER_FAVORITES_USER_ID_B => *user_id,
                USER_FAVORITES_DOUBLE_BUFFER_IDX_B => double_buffer_idx,
                USER_FAVORITES_FAV_IDX_B => each.fav_idx,
                USER_FAVORITES_MTIME_B => bson_m! { "$lt" => mtime },
            };
            UpdatePair::new(&older, each)
        })
        .collect();
    user_favorites_c.bulk_update_one_only(&updates).await?;
    Ok(())
}

/// Sorts in place. The order of those with the same number is kept in both directions.
pub fn sort_user_favorites_by_fav_idx(user_favorites: &mut [UserFavorites], ascending: bool) {
    if ascending {
        user_favorites.sort_by_key(|each| each.fav_idx);
    } else {
        user_favorites.sort_by_key(|each| Reverse(each.fav_idx));
    }
}

/// Sorts `user_favorites`. The favorites of the folder come first, then those of each folder in it.
///
/// Panics when the numbers in `meta`, or in a folder, do not fit the favorites, as Go does.
///
/// Err: `ERR_INVALID_USER_FAVORITES` if the number of favorites is not the one in `meta`.
pub fn user_favorites_to_fav(
    meta: &FolderMeta,
    user_favorites: &mut [UserFavorites],
    depth: isize,
) -> Result<Fav> {
    if user_favorites.len() as isize != meta.fav_num {
        return Err(ERR_INVALID_USER_FAVORITES);
    }

    sort_user_favorites_by_fav_idx(user_favorites, true);

    let n_level0 = meta
        .n_lines
        .wrapping_add(meta.n_folders)
        .wrapping_add(meta.n_boards);
    let (first, mut the_rest) = user_favorites.split_at_mut(n_level0 as usize);

    let mut f = Fav::new(depth).expect("the folders are nested too deeply");
    f.fav_num = meta.fav_num;
    f.n_boards = meta.n_boards as i16;
    f.n_lines = meta.n_lines as i8;
    f.n_folders = meta.n_folders as i8;
    f.line_id = Lid(meta.n_lines as i8);
    f.folder_id = Fid(meta.n_folders as i8);
    f.favh = first.iter().map(user_favorites_to_fav_type).collect();

    for (each, each_fav_type) in first.iter().zip(&mut f.favh) {
        if each.the_type != FAVT_FOLDER {
            continue;
        }

        let each_folder_meta = each.folder_meta.as_ref().expect("the folder has no meta");
        let (each_first, others) = the_rest.split_at_mut(each_folder_meta.fav_num as usize);
        the_rest = others;
        let each_fav = user_favorites_to_fav(each_folder_meta, each_first, depth + 1)?;
        if let Some(each_folder) = each_fav_type.cast_folder() {
            each_folder.this_folder = Some(Box::new(each_fav));
        }
    }

    Ok(f)
}

/// deal with only TheType, Attr, Id, Title.
/// do not deal with ThisFolder in this function.
fn user_favorites_to_fav_type(user_favorites: &UserFavorites) -> FavType {
    let the_id = user_favorites.the_id;
    let fp = match user_favorites.the_type {
        FAVT_BOARD => Fp::Board(FavBoard {
            bid: Bid(the_id as i32),
            ..Default::default()
        }),
        FAVT_LINE => Fp::Line(FavLine {
            lid: Lid(the_id as i8),
        }),
        FAVT_FOLDER => Fp::Folder(FavFolder {
            fid: Fid(the_id as i8),
            title: user_favorites.folder_title.clone(),
            this_folder: None,
        }),
        _ => Fp::Nil,
    };
    FavType {
        the_type: user_favorites.the_type,
        attr: user_favorites.attr,
        fp,
        ..Default::default()
    }
}

/// Numbers the favorites in `f` first.
///
/// Panics when a folder has no content, as Go does.
pub fn fav_to_user_favorites(
    f: &mut Fav,
    user_id: &UUserID,
    double_buffer_idx: isize,
    update_nano_ts: NanoTS,
    mtime: NanoTS,
) -> (UserFavoritesMeta, Slice<UserFavorites>) {
    f.set_fav_type_fav_idx(0);

    let meta = UserFavoritesMeta {
        user_id: user_id.clone(),
        double_buffer_idx,
        update_nano_ts,
        mtime,
        folder_meta: FolderMeta::new(f),
    };
    let common = UserFavorites {
        user_id: user_id.clone(),
        double_buffer_idx,
        update_nano_ts,
        mtime,
        ..Default::default()
    };
    let mut user_favorites = Vec::new();
    fav_to_user_favorites_core(f, &common, &mut user_favorites);
    (meta, user_favorites.into())
}

impl FolderMeta {
    fn new(f: &Fav) -> Self {
        FolderMeta {
            fav_num: f.fav_num,
            n_lines: f.n_lines.into(),
            n_boards: f.n_boards.into(),
            n_folders: f.n_folders.into(),
        }
    }
}

/// `common` has the fields that all favorites of the folder share.
fn fav_to_user_favorites_core(
    f: &mut Fav,
    common: &UserFavorites,
    user_favorites: &mut Vec<UserFavorites>,
) {
    // As in Go, a negative number is a panic.
    assert!(f.fav_num >= 0, "the number of favorites is negative");
    for (idx, each) in f.favh.iter_mut().enumerate() {
        user_favorites.push(fav_type_to_user_favorites(each, common, idx as isize));
    }

    for (idx, each) in f.favh.iter_mut().enumerate() {
        if each.the_type != FAVT_FOLDER {
            continue;
        }
        let common = UserFavorites {
            level_idx: set_level_idx(&common.level_idx, idx as isize),
            ..common.clone()
        };
        fav_to_user_favorites_core(this_folder(each), &common, user_favorites);
    }
}

fn this_folder(ft: &mut FavType) -> &mut Fav {
    let folder = ft.cast_folder().expect("the favorite is not a folder");
    folder
        .this_folder
        .as_deref_mut()
        .expect("the folder has no content")
}

fn fav_type_to_user_favorites(
    ft: &mut FavType,
    common: &UserFavorites,
    idx: isize,
) -> UserFavorites {
    let mut user_favorites = UserFavorites {
        fav_idx: ft.fav_idx,
        idx,
        the_type: ft.the_type,
        attr: ft.attr,
        ..common.clone()
    };
    match ft.the_type {
        FAVT_BOARD => {
            let fp = ft.cast_board().expect("the favorite is not a board");
            user_favorites.the_id = fp.bid.0 as isize;
        }
        FAVT_LINE => {
            let fp = ft.cast_line().expect("the favorite is not a line");
            user_favorites.the_id = fp.lid.0.into();
        }
        FAVT_FOLDER => {
            user_favorites.folder_meta = Some(FolderMeta::new(this_folder(ft)));
            if let Some(fp) = ft.cast_folder() {
                user_favorites.the_id = fp.fid.0.into();
                user_favorites.folder_title = fp.title.clone();
            }
        }
        _ => {}
    }
    user_favorites
}
