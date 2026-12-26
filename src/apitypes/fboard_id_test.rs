use super::*;
use crate::db::ERR_NO_DOCUMENTS;
use crate::schema::{BoardSummary as BoardSummaryDB, update_board_summaries};
use crate::testutil::block_on;
use crate::types::NanoTS;

#[test]
fn the_id_of_a_board_is_found_by_its_name() {
    let _types = crate::types::testinit::set_is_test();
    let _db = crate::db::testinit::set_is_test();
    let _schema = crate::schema::testinit::set_is_test();
    block_on(async {
        let board = BoardSummaryDB {
            bboard_id: "10_WhoAmI".into(),
            brdname: "WhoAmI".into(),
            ..Default::default()
        };
        update_board_summaries(&[board], NanoTS(1)).await.unwrap();

        let found = FBoardID::from("WhoAmI").to_bboard_id().await;
        assert_eq!(found, Ok("10_WhoAmI".into()));
        let found = FBoardID::from("whoami").to_bboard_id().await;
        assert_eq!(found, Err(ERR_NO_DOCUMENTS));
    });
}
