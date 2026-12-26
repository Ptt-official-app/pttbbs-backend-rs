use super::testinit::setup_test;
use super::*;
use crate::bson_m;
use crate::go_test;
use crate::testutil::block_on;
use crate::types::{NanoTS, now_nano_ts};

#[test]
fn test_delete_ranks() {
    let t = go_test!("TestDeleteRanks");
    let _state = setup_test();
    let (board, article) = ("test".into(), "test".into());
    let (owner, update_nano_ts) = ("test".into(), NanoTS(1234567890000000000));
    block_on(update_rank(&board, &article, &owner, 1, update_nano_ts)).unwrap();

    t.run_async("test deleting ranks by articles", async {
        let now = now_nano_ts();
        let result = delete_ranks(&board, &vec!["test".into()].into(), now).await;
        assert_eq!(result, Ok(()));
        let query = bson_m! { RANK_OWNER_B => "test".to_string() };
        let got: RankIsDeleted = RANK_C.get().find_one(&query, None).await.unwrap();
        assert!(got.is_deleted);
        assert_eq!(got.update_nano_ts, now);
    });
}
