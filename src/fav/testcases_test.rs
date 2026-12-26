use super::*;
use crate::pttbbs::ptt::fav::{FAVT_BOARD, FAVT_FOLDER, FAVT_LINE, Favh, Fid, Lid};
use crate::pttbbs::ptttype::Bid;

pub fn board(fav_idx: isize, bid: i32) -> FavType {
    FavType {
        fav_idx,
        the_type: FAVT_BOARD,
        attr: Favh(1),
        fp: Fp::Board(FavBoard {
            bid: Bid(bid),
            ..Default::default()
        }),
    }
}

pub fn line(fav_idx: isize, lid: i8) -> FavType {
    FavType {
        fav_idx,
        the_type: FAVT_LINE,
        attr: Favh(1),
        fp: Fp::Line(FavLine { lid: Lid(lid) }),
    }
}

pub fn folder(fav_idx: isize, fid: i8, title: &str, this_folder: Fav) -> FavType {
    FavType {
        fav_idx,
        the_type: FAVT_FOLDER,
        attr: Favh(1),
        fp: Fp::Folder(FavFolder {
            fid: Fid(fid),
            title: title.to_string(),
            this_folder: Some(Box::new(this_folder)),
        }),
    }
}

const TEST_TITLE0: &str = "新的目錄";

fn test_sub_fav(fav_idx: isize) -> Fav {
    Fav {
        fav_num: 1,
        depth: 1,
        n_boards: 1,
        favh: vec![board(fav_idx, 1)],
        ..Default::default()
    }
}

pub fn test_fav0() -> Fav {
    Fav {
        n_boards: 3,
        n_lines: 2,
        n_folders: 1,
        line_id: Lid(2),
        folder_id: Fid(1),
        fav_num: 7,
        favh: vec![
            board(0, 1),
            line(1, 1),
            folder(2, 1, TEST_TITLE0, test_sub_fav(6)),
            line(3, 2),
            board(4, 9),
            board(5, 8),
        ],
        ..Default::default()
    }
}

pub fn test_fav1() -> Fav {
    Fav {
        fav_num: 8,
        n_boards: 2,
        n_lines: 2,
        n_folders: 2,
        line_id: Lid(2),
        folder_id: Fid(2),
        favh: vec![
            line(0, 1),
            folder(1, 1, TEST_TITLE0, test_sub_fav(6)),
            line(2, 2),
            board(3, 9),
            folder(4, 2, TEST_TITLE0, test_sub_fav(7)),
            board(5, 8),
        ],
        ..Default::default()
    }
}

const TEST_TITLE301: &str = "籃球類";
const TEST_TITLE30: &str = "運動類";
const TEST_TITLE31: &str = "這是我的新的目錄";

/// `testSubFav301` with 15 as the first number, and `testSubFav401` with 17.
fn test_sub_fav301(first_idx: isize) -> Fav {
    Fav {
        fav_num: 3,
        n_boards: 3,
        depth: 2,
        favh: vec![
            board(first_idx, 13830),
            board(first_idx + 1, 13650),
            board(first_idx + 2, 14332),
        ],
        ..Default::default()
    }
}

/// `testSubFav30` with 9 as the first number, and `testSubFav40` with 11.
fn test_sub_fav30(first_idx: isize) -> Fav {
    Fav {
        fav_num: 9,
        n_boards: 4,
        n_lines: 1,
        n_folders: 1,
        line_id: Lid(1),
        folder_id: Fid(1),
        depth: 1,
        favh: vec![
            board(first_idx, 14332),
            board(first_idx + 1, 14326),
            line(first_idx + 2, 1),
            board(first_idx + 3, 13703),
            folder(
                first_idx + 4,
                1,
                TEST_TITLE301,
                test_sub_fav301(first_idx + 6),
            ),
            board(first_idx + 5, 13650),
        ],
        ..Default::default()
    }
}

/// `testSubFav31` with 18 as the first number, and `testSubFav41` with 20.
fn test_sub_fav31(first_idx: isize) -> Fav {
    Fav {
        fav_num: 3,
        n_boards: 3,
        depth: 1,
        favh: vec![
            board(first_idx, 13810),
            board(first_idx + 1, 10),
            board(first_idx + 2, 326),
        ],
        ..Default::default()
    }
}

pub fn test_fav3() -> Fav {
    Fav {
        fav_num: 21,
        n_boards: 5,
        n_lines: 2,
        n_folders: 2,
        line_id: Lid(2),
        folder_id: Fid(2),
        favh: vec![
            board(0, 10),
            board(1, 2569),
            line(2, 1),
            board(3, 14468),
            line(4, 2),
            board(5, 1),
            folder(6, 1, TEST_TITLE30, test_sub_fav30(9)),
            folder(7, 2, TEST_TITLE31, test_sub_fav31(18)),
            board(8, 13703),
        ],
        ..Default::default()
    }
}

fn test_fav_with_two_more(bid9: i32, bid10: i32) -> Fav {
    Fav {
        fav_num: 23,
        n_boards: 7,
        n_lines: 2,
        n_folders: 2,
        line_id: Lid(2),
        folder_id: Fid(2),
        favh: vec![
            board(0, 10),
            board(1, 2569),
            line(2, 1),
            board(3, 14468),
            line(4, 2),
            board(5, 1),
            folder(6, 1, TEST_TITLE30, test_sub_fav30(11)),
            folder(7, 2, TEST_TITLE31, test_sub_fav31(20)),
            board(8, 13703),
            board(9, bid9),
            board(10, bid10),
        ],
        ..Default::default()
    }
}

pub fn test_fav4() -> Fav {
    test_fav_with_two_more(14326, 12783)
}

pub fn test_fav5() -> Fav {
    test_fav_with_two_more(21, 23)
}
