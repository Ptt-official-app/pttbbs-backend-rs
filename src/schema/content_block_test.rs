use mongodb::bson::doc;

use super::article_content_info_test::content_blocks;
use super::testinit::setup_test;
use super::*;
use crate::bson_m;
use crate::go_test;
use crate::gocompat::Slice;
use crate::types::NanoTS;

#[test]
fn test_update_content_blocks() {
    let t = go_test!("TestUpdateContentBlocks");
    let _state = setup_test();
    let blocks = content_blocks();
    for _ in 0..2 {
        t.run_async("", async {
            let result = update_content_blocks(&blocks, NanoTS(1234567890000000000)).await;
            assert_eq!(result, Ok(()));

            let query = bson_m! {
                CONTENT_BLOCK_BBOARD_ID_B => blocks[0].bboard_id,
                CONTENT_BLOCK_ARTICLE_ID_B => blocks[0].article_id,
                CONTENT_BLOCK_CONTENT_ID_B => blocks[0].content_id,
            };
            let sort = doc! { CONTENT_BLOCK_IDX_B: 1 };
            let content_block_c = CONTENT_BLOCK_C.get();
            let got = content_block_c.find(&query, 0, None, Some(sort)).await;
            let expected: Slice<ContentBlock> = blocks.clone().into_iter().collect();
            assert_eq!(got, Ok(expected));
        });
    }
}
