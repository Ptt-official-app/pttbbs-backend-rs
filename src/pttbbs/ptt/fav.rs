use crate::go_newtype;

pub const FAV_MAXDEPTH: isize = 5;

go_newtype! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct Fid(pub i8);

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct Lid(pub i8);

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct Favh(pub i8);

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct FavT(pub i8) with FavT::string;
}

pub const FAVH_FAV: Favh = Favh(1);
pub const FAVH_TAG: Favh = Favh(2);
pub const FAVH_UNREAD: Favh = Favh(4);
pub const FAVH_ADM_TAG: Favh = Favh(8);

pub const FAVT_BOARD: FavT = FavT(1);
pub const FAVT_FOLDER: FavT = FavT(2);
pub const FAVT_LINE: FavT = FavT(3);

/// `unsafe.Sizeof` of the C-compatible structs in the `.fav` file, padding included.
pub const SIZE_OF_FAV_BOARD: usize = 12;
pub const SIZE_OF_FAV_FOLDER: usize = 64;
pub const SIZE_OF_FAV_LINE: usize = 1;

impl FavT {
    pub fn string(&self) -> String {
        match *self {
            FAVT_BOARD => "Board",
            FAVT_FOLDER => "Folder",
            FAVT_LINE => "Line",
            _ => "unknown",
        }
        .to_string()
    }

    pub fn is_valid_fav_type(self) -> bool {
        matches!(self, FAVT_BOARD | FAVT_FOLDER | FAVT_LINE)
    }

    pub fn get_type_size(self) -> usize {
        match self {
            FAVT_BOARD => SIZE_OF_FAV_BOARD,
            FAVT_FOLDER => SIZE_OF_FAV_FOLDER,
            FAVT_LINE => SIZE_OF_FAV_LINE,
            _ => 0,
        }
    }
}
