use super::edit_distance::{
    EDBlock, EDInfo, EDInfoMeta, calc_ed_blocks, calc_ed_info_metas, md5s, orig_md5s, to_ed_infos,
};
use super::edit_script::{calc_edit_distance, calc_edit_distance_backtracking};
use super::infer_timestamp::infer_timestamp;
use super::testinit::setup_test;
use crate::go_test;
use crate::gocompat::Slice;
use crate::schema::{Comment, CommentMD5};
use crate::testutil::fixture::dbcs_table;

fn matrix(score_mat: Slice<Slice<i32>>) -> Vec<Vec<i32>> {
    score_mat.into_iter().map(Slice::into_vec).collect()
}

#[test]
fn test_calc_edit_distance() {
    let t = go_test!("Test_calcEditDistance");
    let _state = setup_test();
    for row in dbcs_table("Test_calcEditDistance") {
        t.run(&row.get::<String>("name"), || {
            let comments: Slice<Comment> = row.get("args.comments");
            let orig_comments: Slice<CommentMD5> = row.get("args.allCommentMD5s");
            let score_mat = calc_edit_distance(&md5s(&comments), &orig_md5s(&orig_comments));
            assert_eq!(score_mat, matrix(row.get("expectedScoreMat")));
        });
    }
}

#[test]
fn test_calc_edit_distance_backtracking() {
    let t = go_test!("Test_calcEditDistanceBacktracking");
    let _state = setup_test();
    for row in dbcs_table("Test_calcEditDistanceBacktracking") {
        t.run(&row.get::<String>("name"), || {
            let comments: Slice<Comment> = row.get("args.comments");
            let orig_comments: Slice<CommentMD5> = row.get("args.allCommentMD5s");
            let ops = calc_edit_distance_backtracking(
                &matrix(row.get("args.scoreMat")),
                &md5s(&comments),
                &orig_md5s(&orig_comments),
            );
            let ed_infos = to_ed_infos(&ops, comments, orig_comments);
            assert_eq!(ed_infos, row.get::<Slice<EDInfo>>("expectedEdInfos"));
        });
    }
}

#[test]
fn test_calc_ed_info_metas() {
    let t = go_test!("Test_calcEDInfoMetas");
    let _state = setup_test();
    for row in dbcs_table("Test_calcEDInfoMetas") {
        t.run(&row.get::<String>("name"), || {
            let ed_infos: Slice<EDInfo> = row.get("args.edInfos");
            let metas = calc_ed_info_metas(
                &ed_infos,
                row.get("args.startNanoTS"),
                row.get("args.endNanoTS"),
            );
            assert_eq!(metas, row.get::<Slice<EDInfoMeta>>("expected"));
        });
    }
}

#[test]
fn test_ed_info_meta_to_ed_block() {
    let t = go_test!("TestEDInfoMeta_ToEDBlock");
    let _state = setup_test();
    for row in dbcs_table("TestEDInfoMeta_ToEDBlock") {
        t.run(&row.get::<String>("name"), || {
            let meta: EDInfoMeta = row.get("edInfoMeta");
            let mut ed_infos: Slice<EDInfo> = row.get("args.edInfos");
            let ed_block = meta.to_ed_block(&mut ed_infos);
            assert_eq!(ed_block, row.get::<EDBlock>("expected"));
        });
    }
}

#[test]
fn test_calc_ed_blocks() {
    let t = go_test!("TestCalcEDBlocks");
    let _state = setup_test();
    for row in dbcs_table("TestCalcEDBlocks") {
        t.run(&row.get::<String>("name"), || {
            // The Rust function has no error to return.
            assert!(!row.get::<bool>("wantErr"));
            let ed_blocks = calc_ed_blocks(
                row.get("args.newComments"),
                row.get("args.origComments"),
                row.get("args.articleCreateTime"),
                row.get("args.articleMTime"),
            );
            assert_eq!(ed_blocks, row.get::<Slice<EDBlock>>("expected"));
        });
    }
}

#[test]
fn test_ed_block_align_end_nano_ts() {
    let t = go_test!("TestEDBlock_AlignEndNanoTS");
    let _state = setup_test();
    for row in dbcs_table("TestEDBlock_AlignEndNanoTS") {
        t.run(&row.get::<String>("name"), || {
            let mut ed_block: EDBlock = row.get("edBlock");
            ed_block.align_end_nano_ts();
            assert_eq!(ed_block, row.get::<EDBlock>("expected"));
        });
    }
}

#[test]
fn test_ed_block_forward_infer_ts() {
    let t = go_test!("TestEDBlock_ForwardInferTS");
    let _state = setup_test();
    for row in dbcs_table("TestEDBlock_ForwardInferTS") {
        t.run(&row.get::<String>("name"), || {
            let mut ed_block: EDBlock = row.get("edBlock");
            let next_idx = ed_block.forward_infer_ts(row.get("args.startNanoTS"));
            assert_eq!(next_idx as isize, row.get::<isize>("expectedNextIdx"));
            assert_eq!(ed_block, row.get::<EDBlock>("expected"));
        });
    }
}

#[test]
fn test_ed_block_backward_infer_ts() {
    let t = go_test!("TestEDBlock_BackwardInferTS");
    let _state = setup_test();
    for row in dbcs_table("TestEDBlock_BackwardInferTS") {
        t.run(&row.get::<String>("name"), || {
            let mut ed_block: EDBlock = row.get("edBlock");
            let next_idx: isize = row.get("args.nextIdx");
            ed_block.backward_infer_ts(next_idx as usize, row.get("args.isAlignEndNanoTS"));
            assert_eq!(ed_block, row.get::<EDBlock>("expected"));
        });
    }
}

#[test]
fn test_infer_timestamp() {
    let t = go_test!("TestInferTimestamp");
    let _state = setup_test();
    for row in dbcs_table("TestInferTimestamp") {
        t.run(&row.get::<String>("name"), || {
            let mut ed_blocks: Slice<EDBlock> = row.get("args.edBlocks");
            let article_create_time = ed_blocks[0].start_nano_ts;
            infer_timestamp(
                &mut ed_blocks,
                row.get("args.isForwardOnly"),
                row.get("args.isLastAlignEndNanoTS"),
                article_create_time,
            );
            assert_eq!(ed_blocks, row.get::<Slice<EDBlock>>("expected"));
        });
    }
}
