use std::fs;
use std::io::Cursor;

use super::testcases_test::*;
use super::*;
use crate::go_test;
use crate::pttbbs::ptt::fav::{Fid, Lid};
use crate::pttbbs::ptttype::Bid;
use crate::types::testinit::set_is_test;

fn fav_file(user: &str) -> Vec<u8> {
    fs::read(format!("testcase/home1/t/{user}/.fav")).unwrap()
}

/// Reads a file after its version.
fn read_fav(user: &str) -> Fav {
    Fav::read_favrec(&mut Cursor::new(&fav_file(user)[2..])).unwrap()
}

fn cleaned(mut fav: Fav) -> Fav {
    fav.clean_parent_and_root();
    fav
}

fn sub_folder(fav: &mut Fav, idx: usize) -> &mut Fav {
    let folder = fav.favh[idx].cast_folder().unwrap();
    folder.this_folder.as_mut().unwrap()
}

#[test]
fn test_fav_raw_add_board() {
    let t = go_test!("TestFavRaw_AddBoard");
    let _state = set_is_test();

    let one_board = || Fav {
        link: Link::Root,
        fav_num: 1,
        n_boards: 1,
        favh: vec![board(0, 1)],
        ..Default::default()
    };
    let two_boards = Fav {
        fav_num: 2,
        n_boards: 2,
        favh: vec![board(0, 1), board(1, 2)],
        ..Default::default()
    };

    let mut fav3 = Fav::new(0).unwrap();
    fav3.root().add_board(Bid(1)).unwrap();
    fav3.root().add_folder("").unwrap();
    let sub3 = Fav {
        n_boards: 1,
        fav_num: 1,
        depth: 1,
        favh: vec![board(2, 1)],
        ..Default::default()
    };
    let expected3 = Fav {
        fav_num: 3,
        n_boards: 1,
        n_folders: 1,
        folder_id: Fid(1),
        favh: vec![board(0, 1), folder(1, 1, "", sub3)],
        ..Default::default()
    };

    let mut fav_file3 = read_fav("testUser3");
    fav_file3.root().add_board(Bid(21)).unwrap();

    let mut trees = [
        Fav::new(0).unwrap(),
        one_board(),
        one_board(),
        fav3,
        fav_file3,
    ];
    // name, tree, folder, bid, expected favorite, expected tree, expected position
    let tests = [
        ("add bid = 1", 0, "", 1, board(0, 1), one_board(), 0),
        ("add bid = 1 (again)", 1, "", 1, board(0, 1), one_board(), 0),
        ("add bid = 2", 2, "", 2, board(1, 2), two_boards, 1),
        (
            "add bid = 1 (sub-folder)",
            3,
            ":1",
            1,
            board(2, 1),
            expected3,
            0,
        ),
        (
            "add bid = 23 (after setting up sub-folder)",
            4,
            "",
            23,
            board(10, 23),
            test_fav5(),
            10,
        ),
        (
            "add bid = 23 (after setting up sub-folder) (again)",
            4,
            "",
            23,
            board(10, 23),
            test_fav5(),
            10,
        ),
        (
            "add bid = 21 (after setting up sub-folder) (again)",
            4,
            "",
            21,
            board(9, 21),
            test_fav5(),
            9,
        ),
    ];
    for (name, tree, level_idx, bid, expected_fav_type, expected, expected_idx) in tests {
        t.run(name, || {
            let tree = &mut trees[tree];
            let levels: Vec<&str> = level_idx.split(':').collect();
            let got = tree.locate_fav(&levels).unwrap().add_board(Bid(bid));
            assert_eq!(got, Ok(expected_idx));

            tree.set_fav_type_fav_idx(0);
            let located = tree.locate_fav(&levels).unwrap();
            assert_eq!(located.fav().favh[expected_idx], expected_fav_type);

            tree.clean_parent_and_root();
            assert_eq!(*tree, cleaned(expected));
        });
    }
}

#[test]
fn test_fav_raw_add_line() {
    let t = go_test!("TestFavRaw_AddLine");
    let _state = set_is_test();

    let one_line = Fav {
        link: Link::Root,
        fav_num: 1,
        n_lines: 1,
        line_id: Lid(1),
        favh: vec![line(0, 1)],
        ..Default::default()
    };
    let two_lines = Fav {
        fav_num: 2,
        n_lines: 2,
        line_id: Lid(2),
        favh: vec![line(0, 1), line(1, 2)],
        ..Default::default()
    };
    let tests = [
        ("", Fav::new(0).unwrap(), line(0, 1), one_line.clone()),
        ("add 2nd line", one_line, line(1, 2), two_lines),
    ];
    for (name, mut f, expected_fav_type, expected) in tests {
        t.run(name, || {
            let idx = f.root().add_line().unwrap();
            f.set_fav_type_fav_idx(0);
            f.clean_parent_and_root();
            assert_eq!(f.favh[idx], expected_fav_type);
            assert_eq!(f, cleaned(expected));
        });
    }
}

#[test]
fn test_fav_raw_add_folder() {
    let t = go_test!("TestFavRaw_AddFolder");
    let _state = set_is_test();

    let empty = || cleaned(Fav::new(1).unwrap());
    let expected0 = Fav {
        fav_num: 1,
        n_folders: 1,
        folder_id: Fid(1),
        favh: vec![folder(0, 1, "", empty())],
        ..Default::default()
    };
    let mut f1 = Fav::new(0).unwrap();
    f1.root().add_folder("").unwrap();
    let expected1 = Fav {
        fav_num: 2,
        n_folders: 2,
        folder_id: Fid(2),
        favh: vec![folder(0, 1, "", empty()), folder(1, 2, "", empty())],
        ..Default::default()
    };
    let tests = [
        (
            Fav::new(0).unwrap(),
            folder(0, 1, "", empty()),
            cleaned(expected0),
        ),
        (f1, folder(1, 2, "", empty()), cleaned(expected1)),
    ];
    for (mut f, expected_fav_type, expected) in tests {
        t.run("", || {
            let idx = f.root().add_folder("").unwrap();
            f.set_fav_type_fav_idx(0);
            f.clean_parent_and_root();
            assert_eq!(f.favh[idx], expected_fav_type);
            assert_eq!(f, expected);
        });
    }
}

#[test]
fn test_read_favrec() {
    let t = go_test!("TestReadFavrec");
    let _state = set_is_test();

    let tests = [
        ("testUser", test_fav0()),
        ("testUser2", test_fav1()),
        ("testUser3", test_fav3()),
        ("testUser4", test_fav4()),
    ];
    for (user, expected) in tests {
        t.run("", || {
            let mut got = read_fav(user);
            got.set_fav_type_fav_idx(0);
            got.clean_parent_and_root();
            assert_eq!(got, expected);
        });
    }
}

#[test]
fn test_fav_write_favrec() {
    let t = go_test!("TestFav_WriteFavrec");
    let _state = set_is_test();

    for (fav, user) in [(test_fav0(), "testUser"), (test_fav1(), "testUser2")] {
        t.run("", || {
            let mut file = Vec::new();
            fav.write_favrec(&mut file).unwrap();
            assert_eq!(file, fav_file(user));
        });
    }
}

#[test]
fn test_fav_locate_fav() {
    let t = go_test!("TestFav_LocateFav");
    let _state = set_is_test();

    let mut fav0 = read_fav("testUser");
    let sub_fav0 = sub_folder(&mut fav0.clone(), 2).clone();
    let tests: [(&[&str], Option<Fav>); 3] = [
        (&[""], Some(fav0.clone())),
        (&["", "1"], None),
        (&["", "2"], Some(sub_fav0)),
    ];
    for (level_idx_list, expected) in tests {
        t.run("", || {
            let got = fav0.locate_fav(level_idx_list).ok();
            assert_eq!(got.map(|got| got.fav().clone()), expected);
        });
    }
}

#[test]
fn test_fav_delete_idx() {
    let t = go_test!("TestFav_DeleteIdx");
    let _state = set_is_test();

    let mut want0 = read_fav("testUser");
    want0.favh.remove(0);
    want0.fav_num -= 1;
    want0.n_boards -= 1;

    let mut want1 = read_fav("testUser");
    want1.fav_num -= sub_folder(&mut want1, 2).fav_num;
    let want1_folder = sub_folder(&mut want1, 2);
    want1_folder.fav_num -= 1;
    want1_folder.n_boards -= 1;
    want1_folder.favh.clear();

    let mut want2 = read_fav("testUser");
    want2.fav_num -= 1 + sub_folder(&mut want2, 2).fav_num;
    want2.n_folders -= 1;
    want2.favh.remove(2);

    let tests: [(&str, &[&str], isize, Fav); 3] = [
        ("remove a board", &[""], 0, want0),
        ("remove board in a folder", &["", "2"], 0, want1),
        ("remove folder", &[""], 2, want2),
    ];
    for (name, level_idx_list, idx, want) in tests {
        t.run(name, || {
            let mut root = read_fav("testUser");
            let mut located = root.locate_fav(level_idx_list).unwrap();
            located.delete_idx(idx).unwrap();
            assert_eq!(root, want);
        });
    }
}

#[test]
fn test_fav_raw_add_folder_max_folder() {
    let _t = go_test!("TestFavRaw_AddFolder_maxFolder");
    let _state = set_is_test();

    let mut f = Fav::new(0).unwrap();
    // n_folders is the limit to check, not n_lines.
    f.n_folders = MAX_FOLDER;
    assert_eq!(f.root().add_folder(""), Err(ERR_TOO_MANY_FOLDERS));

    let mut f = Fav::new(0).unwrap();
    f.n_lines = MAX_FOLDER;
    assert!(f.root().add_folder("").is_ok());
}

#[test]
fn test_read_favrec_negative_count() {
    let t = go_test!("TestReadFavrec_negativeCount");
    let _state = set_is_test();

    let tests = [
        ("negative boards", [0xff, 0xff, 0, 0]),
        ("negative lines", [0, 0, 0xff, 0]),
        ("negative folders", [0, 0, 0, 0xff]),
    ];
    for (name, bytes) in tests {
        t.run(name, || {
            let got = Fav::read_favrec(&mut Cursor::new(bytes));
            assert_eq!(got, Err(ERR_INVALID_FAV_RECORD));
        });
    }
}

#[test]
fn test_fav_locate_fav_out_of_range() {
    let t = go_test!("TestFav_LocateFav_outOfRange");
    let _state = set_is_test();

    let mut f = Fav::new(0).unwrap();
    f.root().add_folder("").unwrap();

    for idx in ["99", "-1", "1"] {
        t.run(idx, || {
            let got = f.locate_fav(&["", idx]).err();
            assert_eq!(got, Some(ERR_INVALID_LEVEL_IDX));
        });
    }

    assert!(f.locate_fav(&["", "0"]).is_ok());
}

#[test]
fn test_fav_delete_idx_negative() {
    let _t = go_test!("TestFav_DeleteIdx_negative");
    let _state = set_is_test();

    let mut f = Fav::new(0).unwrap();
    f.root().add_folder("").unwrap();
    assert_eq!(f.root().delete_idx(-1), Err(ERR_INVALID_FAV_RECORD));
}

/// `Fav.IncreaseFavNum` goes up to the parents, and `isMaxSize` looks at the root.
#[test]
fn a_linked_folder_counts_in_the_root() {
    let mut f = Fav::new(0).unwrap();
    f.root().add_folder("").unwrap();
    f.locate_fav(&["", "0"]).unwrap().add_folder("").unwrap();

    let mut inner = f.locate_fav(&["", "0", "0"]).unwrap();
    inner.add_line().unwrap();
    assert_eq!(f.fav_num, 3);

    f.fav_num = MAX_FAV;
    let mut inner = f.locate_fav(&["", "0", "0"]).unwrap();
    assert_eq!(inner.add_line(), Err(ERR_TOO_MANY_FAVS));
    assert_eq!(inner.add_board(Bid(1)), Err(ERR_TOO_MANY_FAVS));
    assert_eq!(inner.add_folder(""), Err(ERR_TOO_MANY_FAVS));
}

/// `UserFavoritesToFav` builds each folder with `NewFav(nil, nil, depth)`.
#[test]
fn a_folder_that_is_its_own_root_counts_alone() {
    let mut f = Fav::new(0).unwrap();
    f.fav_num = MAX_FAV;
    f.favh.push(folder(0, 1, "", Fav::new(1).unwrap()));

    let mut inner = f.locate_fav(&["", "0"]).unwrap();
    assert_eq!(inner.add_board(Bid(1)), Ok(0));
    assert_eq!(inner.fav().fav_num, 1);
    assert_eq!(f.fav_num, MAX_FAV);
}

#[test]
fn folders_are_at_most_five_levels_deep() {
    let mut f = Fav::new(0).unwrap();
    let mut levels = vec![""];
    for _ in 0..4 {
        f.locate_fav(&levels).unwrap().add_folder("").unwrap();
        levels.push("0");
    }
    let got = f.locate_fav(&levels).unwrap().add_folder("");
    assert_eq!(got, Err(ERR_TOO_MUCH_DEPTH));
}

/// The file comes from another server, so a cut one must be an error.
#[test]
fn a_cut_file_is_an_error() {
    let _state = set_is_test();
    let file = &fav_file("testUser")[2..];
    // Go seeks over the padding of the last board, so it does not miss those bytes.
    let padding = 3;
    for length in 0..file.len() - padding {
        let got = Fav::read_favrec(&mut Cursor::new(&file[..length]));
        assert!(got.is_err(), "{length} of {} bytes", file.len());
    }
}
