use std::collections::BTreeMap;
use std::sync::Arc;

use serde::Deserialize;

use super::testinit::setup_test;
use super::*;
use crate::gocompat::Map;
use crate::gocompat::error::Result;
use crate::testutil::fixture::json;
use crate::types::{BRDNAME_BLACK_LIST_MAP_FILENAME, BRDNAME_WHITE_LIST_MAP_FILENAME};

/// Go accepts them, but `docs/differences.md` says that the Rust version does not.
const REFUSED_NUMBERS: [&str; 2] = ["a: 010\n", "a: 1_000\n"];

#[derive(Deserialize)]
struct Case {
    content: String,
    white: Option<BTreeMap<String, isize>>,
    white_is_valid: bool,
    black: Option<BTreeMap<String, bool>>,
    black_is_valid: bool,
}

type List<T> = Option<Arc<Map<String, T>>>;

fn to_btree_map<T: Clone>(list: List<T>) -> BTreeMap<String, T> {
    let list = list.unwrap();
    let entries = list.iter();
    entries.map(|(k, v)| (k.clone(), v.clone())).collect()
}

fn check<T: Clone + PartialEq + std::fmt::Debug>(
    content: &str,
    refreshed: Result<usize>,
    list: List<T>,
    go: Option<BTreeMap<String, T>>,
    is_valid: bool,
) {
    let refreshed = refreshed.ok();
    let go = go.unwrap_or_default();
    assert_eq!(refreshed, is_valid.then_some(go.len()), "{content:?}");
    if is_valid {
        assert_eq!(to_btree_map(list), go, "{content:?}");
    } else {
        assert_eq!(list, None, "{content:?} replaced the list");
    }
}

#[test]
fn the_files_with_boards_are_read_like_go() {
    let _state = setup_test();
    let filename = std::env::temp_dir().join(format!("brdnames-{}.yaml", std::process::id()));
    let previous = [
        BRDNAME_WHITE_LIST_MAP_FILENAME.replace(filename.to_str().unwrap().into()),
        BRDNAME_BLACK_LIST_MAP_FILENAME.replace(filename.to_str().unwrap().into()),
    ];

    let cases: Vec<Case> = json("api/lists.json");
    assert!(cases.len() > 60);
    for each in cases {
        std::fs::write(&filename, &each.content).unwrap();
        BRDNAME_WHITE_LIST_MAP.set(None);
        BRDNAME_BLACK_LIST_MAP.set(None);
        let is_refused = REFUSED_NUMBERS.contains(&each.content.as_str());
        let white_is_valid = each.white_is_valid && !is_refused;
        let white = refresh_brdname_white_list_map();
        let list = BRDNAME_WHITE_LIST_MAP.get();
        check(&each.content, white, list, each.white, white_is_valid);
        let black = refresh_brdname_black_list_map();
        let list = BRDNAME_BLACK_LIST_MAP.get();
        check(&each.content, black, list, each.black, each.black_is_valid);
    }

    std::fs::remove_file(&filename).unwrap();
    refresh_brdname_white_list_map().expect_err("the file is gone");
    let [white, black] = previous;
    BRDNAME_WHITE_LIST_MAP_FILENAME.set(white);
    BRDNAME_BLACK_LIST_MAP_FILENAME.set(black);
    assert_eq!(refresh_brdname_white_list_map().unwrap(), 0);
}
