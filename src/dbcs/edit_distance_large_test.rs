use super::edit_distance::{
    ED_OP_ADD, ED_OP_DELETE, ED_OP_SAME, EDInfo, calc_ed_infos, md5s, orig_md5s, to_ed_infos,
};
use super::edit_script::append_linear_space_ed_ops;
use crate::go_test;
use crate::gocompat::Slice;
use crate::schema::{Comment, CommentMD5};
use crate::testutil::allocated::total_alloc;
use crate::testutil::fixture::dbcs_var;
use crate::types::NanoTS;

pub(super) fn new_comment(md5: &str) -> Comment {
    Comment {
        md5: md5.to_string(),
        ..Comment::default()
    }
}

pub(super) fn orig_comment(md5: &str) -> CommentMD5 {
    CommentMD5 {
        md5: md5.to_string(),
        sort_time: NanoTS(1),
        ..CommentMD5::default()
    }
}

/// `count` numbers that `alignments_test.go` packed, four in a byte.
pub(super) fn unpack(packed: &[u8], count: usize) -> Vec<u8> {
    (0..count)
        .map(|idx| packed[idx / 4] >> (idx % 4 * 2) & 3)
        .collect()
}

/// Checks that the infos cover every new and original comment exactly once in order, and that only
/// equal MD5s are the same. Returns the number of the same comments.
fn assert_monotone_alignment(
    ed_infos: &[EDInfo],
    new_comments: &[Comment],
    orig_comments: &[CommentMD5],
) -> usize {
    let mut news = new_comments.iter();
    let mut origs = orig_comments.iter();
    let mut n_same = 0;
    for each in ed_infos {
        let (new, orig) = (each.new_comment.as_deref(), each.orig_comment.as_deref());
        match each.op {
            ED_OP_ADD => assert_eq!((new, orig), (Some(news.next().unwrap()), None)),
            ED_OP_DELETE => assert_eq!((new, orig), (None, Some(origs.next().unwrap()))),
            ED_OP_SAME => {
                assert_eq!(new, Some(news.next().unwrap()));
                assert_eq!(orig, Some(origs.next().unwrap()));
                assert_eq!(new.unwrap().md5, orig.unwrap().md5);
                n_same += 1;
            }
            op => panic!("unexpected op: {op:?}"),
        }
    }
    assert_eq!((news.len(), origs.len()), (0, 0));
    n_same
}

/// Editing the first comment of a long thread must not allocate an O(N*M) matrix, and the rest of
/// the comments must still be paired.
#[test]
fn test_calc_ed_infos_large_edited_first_comment() {
    let _t = go_test!("Test_calcEDInfos_largeEditedFirstComment");
    const N_COMMENTS: usize = 10000;

    let mut new_comments: Slice<Comment> = (0..N_COMMENTS)
        .map(|idx| new_comment(&idx.to_string()))
        .collect::<Vec<_>>()
        .into();
    let orig_comments: Slice<CommentMD5> = (0..N_COMMENTS)
        .map(|idx| orig_comment(&idx.to_string()))
        .collect::<Vec<_>>()
        .into();
    new_comments[0] = new_comment("edited");

    let (news, origs) = (new_comments.clone(), orig_comments.clone());
    let (ed_infos, n_bytes) = total_alloc(|| calc_ed_infos(news, origs));

    // The full matrix would need about N_COMMENTS*N_COMMENTS*4 = 400MB.
    assert!(n_bytes < 32 << 20, "{n_bytes} bytes");
    assert_eq!(
        assert_monotone_alignment(&ed_infos, &new_comments, &orig_comments),
        N_COMMENTS - 1
    );
}

/// The linear-space path must find as many same comments as the full DP.
#[test]
fn test_append_linear_space_ed_infos_same_edit_distance_as_full_dp() {
    const NAME: &str = "Test_appendLinearSpaceEDInfos_sameEditDistanceAsFullDP";
    let _t = go_test!("Test_appendLinearSpaceEDInfos_sameEditDistanceAsFullDP");
    let records: crate::gocompat::Bytes = dbcs_var("alignments", NAME);

    let mut rest = &records[..];
    let mut n_records = 0;
    while let [n_new, n_orig, expected_n_same, packed @ ..] = rest {
        let (n_new, n_orig) = (*n_new as usize, *n_orig as usize);
        let (digits, next) = packed.split_at((n_new + n_orig).div_ceil(4));
        let digits = unpack(digits, n_new + n_orig);
        let md5 = |digit: &u8| digit.to_string();
        let new_comments: Slice<Comment> = digits[..n_new]
            .iter()
            .map(|digit| new_comment(&md5(digit)))
            .collect::<Vec<_>>()
            .into();
        let orig_comments: Slice<CommentMD5> = digits[n_new..]
            .iter()
            .map(|digit| orig_comment(&md5(digit)))
            .collect::<Vec<_>>()
            .into();

        let mut ops = Vec::new();
        append_linear_space_ed_ops(&mut ops, &md5s(&new_comments), &orig_md5s(&orig_comments));
        let ed_infos = to_ed_infos(&ops, new_comments.clone(), orig_comments.clone());
        let n_same = assert_monotone_alignment(&ed_infos, &new_comments, &orig_comments);
        assert_eq!(n_same, *expected_n_same as usize, "{digits:?} {n_new}");

        rest = next;
        n_records += 1;
    }
    assert_eq!((rest.len(), n_records), (0, 20000));
}
