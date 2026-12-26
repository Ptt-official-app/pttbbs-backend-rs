use super::{FavBoard, FavFolder, FavLine};
use crate::pttbbs::ptt::fav::{FAVT_BOARD, FAVT_FOLDER, FAVT_LINE, FavT, Favh};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FavType {
    pub fav_idx: isize,
    pub the_type: FavT,
    pub attr: Favh,
    pub fp: Fp,
}

/// The `any` of `FavType.Fp`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Fp {
    #[default]
    Nil,
    Board(FavBoard),
    Line(FavLine),
    Folder(FavFolder),
}

/// The record in the field, which is created when it is nil. `None` when the field has a record
/// of another type.
macro_rules! cast {
    ($($name:ident: $variant:ident($record:ty);)*) => {$(
        pub fn $name(&mut self) -> Option<&mut $record> {
            if matches!(self.fp, Fp::Nil) {
                self.fp = Fp::$variant(<$record>::default());
            }
            match &mut self.fp {
                Fp::$variant(record) => Some(record),
                _ => None,
            }
        }
    )*};
}

impl FavType {
    cast! {
        cast_folder: Folder(FavFolder);
        cast_board: Board(FavBoard);
        cast_line: Line(FavLine);
    }

    /// Panics when the record has another type than `the_type`, as Go does.
    pub fn get_id(&self) -> isize {
        match (self.the_type, &self.fp) {
            (FAVT_BOARD, Fp::Board(board)) => board.bid.0 as isize,
            (FAVT_LINE, Fp::Line(line)) => isize::from(line.lid.0),
            (FAVT_FOLDER, Fp::Folder(folder)) => isize::from(folder.fid.0),
            (FAVT_BOARD | FAVT_LINE | FAVT_FOLDER, Fp::Nil) => 0,
            (FAVT_BOARD | FAVT_LINE | FAVT_FOLDER, _) => {
                panic!("the favorite is not a {}", self.the_type.string())
            }
            _ => 0,
        }
    }
}
