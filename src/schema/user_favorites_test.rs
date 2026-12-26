use super::testcases_test::{test_fav_meta0, test_fav_meta1};
use super::testinit::setup_test;
use super::*;
use crate::fav::testcases_test::{test_fav0, test_fav1};
use crate::go_test;
use crate::gocompat::Slice;
use crate::testutil::{block_on, fixture};
use crate::types::NanoTS;

fn test_user_favorites0() -> Slice<UserFavorites> {
    fixture::schema_var("testUserFavorites0")
}

fn test_user_favorites1() -> Slice<UserFavorites> {
    fixture::schema_var("testUserFavorites1")
}

#[test]
fn test_fav_to_user_favorites() {
    let t = go_test!("TestFavToUserFavorites");
    let cases = [
        (
            test_fav0(),
            1234567890000000000,
            test_fav_meta0(),
            test_user_favorites0(),
        ),
        (
            test_fav1(),
            1234567890000000001,
            test_fav_meta1(),
            test_user_favorites1(),
        ),
    ];
    for (mut fav, nano_ts, expected_meta, expected_favorites) in cases {
        t.run("", || {
            let nano_ts = NanoTS(nano_ts);
            let (meta, favorites) =
                fav_to_user_favorites(&mut fav, &"SYSOP".into(), 0, nano_ts, nano_ts);
            assert_eq!(meta, expected_meta);
            assert_eq!(favorites, expected_favorites);
        });
    }
}

#[test]
fn test_user_favorites_to_fav() {
    let t = go_test!("TestUserFavoritesToFav");
    let cases = [
        (test_fav_meta0(), test_user_favorites0(), test_fav0()),
        (test_fav_meta1(), test_user_favorites1(), test_fav1()),
    ];
    for (meta, mut favorites, expected) in cases {
        t.run("", || {
            let mut got = user_favorites_to_fav(&meta.folder_meta, &mut favorites, 0).unwrap();
            got.set_fav_type_fav_idx(0);
            got.clean_parent_and_root();
            assert_eq!(got, expected);
        });
    }
}

#[test]
fn test_update_user_favorites() {
    let t = go_test!("TestUpdateUserFavorites");
    let _state = setup_test();

    let cases = [
        (test_user_favorites0(), 1234567890000000000),
        (test_user_favorites1(), 1234567890000000001),
    ];
    let user_id = "SYSOP".into();
    for (favorites, mtime) in cases {
        t.run_async("", async {
            let mtime = NanoTS(mtime);
            let result = update_user_favorites(&user_id, 0, &favorites, mtime, mtime).await;
            assert_eq!(result, Ok(()));

            let got = get_user_favorites(&user_id, 0, &"".into(), 0, true, 100, mtime).await;
            let mut got = got.unwrap();
            sort_user_favorites_by_fav_idx(&mut got, true);
            assert_eq!(*got, favorites[..6]);
        });
    }
}

#[test]
fn test_get_user_favorites() {
    let t = go_test!("TestGetUserFavorites");
    let _state = setup_test();

    let favorites = test_user_favorites1();
    let mtime = NanoTS(1234567890000000001);
    let user_id = "SYSOP".into();
    block_on(update_user_favorites(&user_id, 0, &favorites, mtime, mtime)).unwrap();

    for (level_idx, start_idx, expected) in [
        ("", 0, 0..3),
        ("", 2, 2..5),
        (":1", 0, 6..7),
        (":4", 0, 7..8),
    ] {
        t.run_async("", async {
            let level_idx = level_idx.into();
            let got = get_user_favorites(&user_id, 0, &level_idx, start_idx, true, 3, mtime).await;
            let mut got = got.unwrap();
            sort_user_favorites_by_fav_idx(&mut got, true);
            assert_eq!(got, Slice::from(favorites[expected].to_vec()));
        });
    }
}
