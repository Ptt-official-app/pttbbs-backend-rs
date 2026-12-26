//! The calls of `tools/schema/user_calls_test.go` whose arguments cannot be stored as they are, and
//! the forms in which they are recorded.

use super::*;
use crate::boardd;
use crate::fav::{Fav, FavBoard, FavFolder, FavLine, FavType, Fp, Link};
use crate::go_struct;
use crate::gocompat::Slice;
use crate::pttbbs::bbs::UUserID;
use crate::pttbbs::ptt::fav::{FavT, Favh, Fid, Lid};
use crate::pttbbs::ptttype::Bid;
use crate::types::NanoTS;

go_struct! {
    /// `rustPBBoard`
    #[derive(Debug, Clone)]
    pub(super) struct PBBoard {
        bid: u32 => Bid bson: "bid";
        name: String => Name bson: "name";
        title: String => Title bson: "title";
        bclass: String => Bclass bson: "bclass";
        raw_moderators: String => RawModerators bson: "raw_moderators";
        parent: u32 => Parent bson: "parent";
        num_users: u32 => NumUsers bson: "num_users";
        num_posts: u32 => NumPosts bson: "num_posts";
        attributes: u32 => Attributes bson: "attributes";
    }

    /// `rustFav`
    #[derive(Debug, Clone)]
    pub(super) struct PlainFav {
        fav_num: isize => FavNum bson: "fav_num";
        depth: isize => Depth bson: "depth";
        is_root: bool => IsRoot bson: "is_root";
        n_boards: i16 => NBoards bson: "n_boards";
        n_lines: i8 => NLines bson: "n_lines";
        n_folders: i8 => NFolders bson: "n_folders";
        line_id: i8 => LineID bson: "line_id";
        folder_id: i8 => FolderID bson: "folder_id";
        favh: Slice<PlainFavType> => Favh bson: "favh";
    }

    /// `rustFavType`
    #[derive(Debug, Clone)]
    pub(super) struct PlainFavType {
        fav_idx: isize => FavIdx bson: "fav_idx";
        the_type: i8 => TheType bson: "the_type";
        attr: i8 => Attr bson: "attr";
        kind: String => Kind bson: "kind";
        id: i32 => ID bson: "id";
        title: String => Title bson: "title";
        this_folder: Option<PlainFav> => ThisFolder bson: "this_folder";
    }
}

pub(super) async fn new_board_summary_from_plain_pb_board(
    b: &PBBoard,
    update_nano_ts: NanoTS,
) -> BoardSummary {
    let board = boardd::Board {
        bid: b.bid,
        name: b.name.clone(),
        title: b.title.clone(),
        bclass: b.bclass.clone(),
        raw_moderators: b.raw_moderators.clone(),
        parent: b.parent,
        num_users: b.num_users,
        num_posts: b.num_posts,
        attributes: b.attributes,
        ..Default::default()
    };
    new_board_summary_from_pb_board(&board, update_nano_ts).await
}

impl PlainFav {
    fn to_fav(&self) -> Fav {
        Fav {
            fav_num: self.fav_num,
            depth: self.depth,
            link: if self.is_root {
                Link::Root
            } else {
                Default::default()
            },
            n_boards: self.n_boards,
            n_lines: self.n_lines,
            n_folders: self.n_folders,
            line_id: Lid(self.line_id),
            folder_id: Fid(self.folder_id),
            favh: self.favh.iter().map(PlainFavType::to_fav_type).collect(),
        }
    }
}

impl From<&Fav> for PlainFav {
    fn from(f: &Fav) -> Self {
        PlainFav {
            fav_num: f.fav_num,
            depth: f.depth,
            is_root: matches!(f.link, Link::Root),
            n_boards: f.n_boards,
            n_lines: f.n_lines,
            n_folders: f.n_folders,
            line_id: f.line_id.0,
            folder_id: f.folder_id.0,
            favh: Slice::from(f.favh.iter().map(PlainFavType::from).collect::<Vec<_>>()),
        }
    }
}

impl PlainFavType {
    fn to_fav_type(&self) -> FavType {
        let fp = match self.kind.as_str() {
            "board" => Fp::Board(FavBoard {
                bid: Bid(self.id),
                ..Default::default()
            }),
            "line" => Fp::Line(FavLine {
                lid: Lid(self.id as i8),
            }),
            "folder" => Fp::Folder(FavFolder {
                fid: Fid(self.id as i8),
                title: self.title.clone(),
                this_folder: self.this_folder.as_ref().map(|f| Box::new(f.to_fav())),
            }),
            _ => Fp::Nil,
        };
        FavType {
            fav_idx: self.fav_idx,
            the_type: FavT(self.the_type),
            attr: Favh(self.attr),
            fp,
        }
    }
}

impl From<&FavType> for PlainFavType {
    fn from(ft: &FavType) -> Self {
        let (kind, id) = match &ft.fp {
            Fp::Board(board) => ("board", board.bid.0),
            Fp::Line(line) => ("line", line.lid.0.into()),
            Fp::Folder(folder) => ("folder", folder.fid.0.into()),
            Fp::Nil => ("", 0),
        };
        let mut plain = PlainFavType {
            fav_idx: ft.fav_idx,
            the_type: ft.the_type.0,
            attr: ft.attr.0,
            kind: kind.into(),
            id,
            ..Default::default()
        };
        if let Fp::Folder(folder) = &ft.fp {
            plain.title = folder.title.clone();
            plain.this_folder = folder.this_folder.as_deref().map(PlainFav::from);
        }
        plain
    }
}

/// `rustFavToUserFavorites`
pub(super) fn plain_fav_to_user_favorites(
    f: &PlainFav,
    user_id: &UUserID,
    double_buffer_idx: isize,
    update_nano_ts: NanoTS,
    mtime: NanoTS,
) -> (UserFavoritesMeta, Slice<UserFavorites>, PlainFav) {
    let mut f = f.to_fav();
    let (meta, favorites) =
        fav_to_user_favorites(&mut f, user_id, double_buffer_idx, update_nano_ts, mtime);
    (meta, favorites, PlainFav::from(&f))
}

/// `rustUserFavoritesToFav`
pub(super) fn user_favorites_to_plain_fav(
    meta: &FolderMeta,
    mut favorites: Slice<UserFavorites>,
    depth: isize,
) -> (Option<PlainFav>, Slice<UserFavorites>, String) {
    match user_favorites_to_fav(meta, &mut favorites, depth) {
        Ok(f) => (Some(PlainFav::from(&f)), favorites, String::new()),
        Err(e) => (None, favorites, e.to_string()),
    }
}
