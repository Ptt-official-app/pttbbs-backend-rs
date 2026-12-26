use super::edit_distance::{EDOp, calc_ed_blocks, calc_ed_infos};
use super::edit_distance_large_test::{new_comment, orig_comment, unpack};
use crate::go_test;
use crate::gocompat::{Bytes, Slice};
use crate::schema::{Comment, CommentMD5};
use crate::testutil::allocated::total_alloc;
use crate::testutil::fixture::dbcs_var;
use crate::types::NanoTS;

/// Trimming the common prefix must not change the result of the full DP and the backtracking.
#[test]
fn test_calc_ed_infos_same_as_full_dp() {
    let _t = go_test!("Test_calcEDInfos_sameAsFullDP");
    let records: Bytes = dbcs_var("alignments", "Test_calcEDInfos_sameAsFullDP");

    let mut rest = &records[..];
    let mut n_records = 0;
    while let [n_new, n_orig, n_ops, packed @ ..] = rest {
        let (n_new, n_orig) = (*n_new as usize, *n_orig as usize);
        let (digits, packed) = packed.split_at((n_new + n_orig).div_ceil(4));
        let digits = unpack(digits, n_new + n_orig);
        let (ops, next) = packed.split_at((*n_ops as usize).div_ceil(4));
        let expected: Vec<EDOp> = unpack(ops, *n_ops as usize).into_iter().map(EDOp).collect();

        let new_comments: Slice<Comment> = digits[..n_new]
            .iter()
            .map(|digit| new_comment(&digit.to_string()))
            .collect::<Vec<_>>()
            .into();
        let orig_comments: Slice<CommentMD5> = digits[n_new..]
            .iter()
            .map(|digit| orig_comment(&digit.to_string()))
            .collect::<Vec<_>>()
            .into();
        let (mut news, mut origs) = (new_comments.iter(), orig_comments.iter());

        let got = calc_ed_infos(new_comments.clone(), orig_comments.clone());
        let ops: Vec<EDOp> = got.iter().map(|each| each.op).collect();
        assert_eq!(ops, expected, "{digits:?} {n_new}");
        for each in &got {
            if let Some(comment) = &each.new_comment {
                assert_eq!(Some(&**comment), news.next());
            }
            let sort_time = each.orig_comment.as_ref().map(|comment| {
                assert_eq!(Some(&**comment), origs.next());
                comment.sort_time
            });
            assert_eq!(each.sort_time, sort_time.unwrap_or_default());
        }
        assert_eq!((news.len(), origs.len()), (0, 0));

        rest = next;
        n_records += 1;
    }
    assert_eq!((rest.len(), n_records), (0, 20000));
}

/// Appending to a long comment list must not allocate an O(N*M) matrix.
#[test]
fn test_calc_ed_blocks_append_only_memory() {
    let _t = go_test!("TestCalcEDBlocks_appendOnlyMemory");
    const N_ORIG: usize = 5000;

    let mut new_comments = Slice::nil();
    let mut orig_comments = Slice::nil();
    for idx in 0..N_ORIG {
        let md5 = idx.to_string();
        new_comments.push(Comment {
            sort_time: NanoTS(2),
            ..new_comment(&md5)
        });
        orig_comments.push(CommentMD5 {
            sort_time: NanoTS(2),
            ..orig_comment(&md5)
        });
    }
    new_comments.push(Comment {
        sort_time: NanoTS(3),
        ..new_comment("new")
    });

    let (ed_blocks, n_bytes) =
        total_alloc(|| calc_ed_blocks(new_comments, orig_comments, NanoTS(1), NanoTS(4)));

    assert!(!ed_blocks.is_empty());
    // The full matrix would need about N_ORIG*N_ORIG*8 = 200MB.
    assert!(n_bytes < 20 << 20, "{n_bytes} bytes");
}
