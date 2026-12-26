use serde_json::{Map, Value};

use super::*;
use crate::go_test;
use crate::gocompat::json;
use crate::pttbbs::ptttype::BoardStatAttr;

#[test]
fn test_board_summary_json_optional_fields() {
    let _t = go_test!("TestBoardSummaryJSONOptionalFields");
    for enabled in [false, true] {
        let summary = BoardSummary {
            is_popular: enabled,
            stat_attr: BoardStatAttr(enabled.into()),
            ..Default::default()
        };
        let data = json::to_vec(&summary).unwrap();
        let fields: Map<String, Value> = serde_json::from_slice(&data).unwrap();
        for key in ["is_popular", "stat_attr"] {
            assert_eq!(fields.contains_key(key), enabled, "{key}: {fields:?}");
        }
        assert_eq!(fields["is_over_18"], false);
        if enabled {
            assert_eq!(fields["is_popular"], true);
            assert_eq!(fields["stat_attr"], 1);
        }
    }
}
