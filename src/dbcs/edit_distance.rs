use std::mem;

use super::edit_script::calc_ed_ops;
use crate::gocompat::Slice;
use crate::schema::{Comment, CommentMD5};
use crate::types::NanoTS;
use crate::{go_newtype, go_struct};

go_newtype! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct EDOp(pub u8);
}

pub const ED_OP_UNKNOWN: EDOp = EDOp(0);
pub const ED_OP_SAME: EDOp = EDOp(1);
pub const ED_OP_DELETE: EDOp = EDOp(2);
pub const ED_OP_ADD: EDOp = EDOp(3);

go_struct! {
    /// A run of comments that differ, between two comments that are the same.
    #[derive(Debug, Clone, PartialEq)]
    pub struct EDBlock {
        pub new_comments: Slice<EDInfo> => NewComments;
        pub orig_comments: Slice<EDInfo> => OrigComments;
        pub start_nano_ts: NanoTS => StartNanoTS;
        pub end_nano_ts: NanoTS => EndNanoTS;
    }

    /// The comments are in boxes, since an info is moved several times and only holds both when
    /// they are the same.
    #[derive(Debug, Clone, PartialEq)]
    pub struct EDInfo {
        pub op: EDOp => Op;
        pub new_comment: Option<Box<Comment>> => NewComment;
        pub orig_comment: Option<Box<CommentMD5>> => OrigComment;
        pub sort_time: NanoTS => SortTime;
    }

    #[derive(Debug, Clone, PartialEq)]
    pub(super) struct EDInfoMeta {
        /// Not included.
        pub start_nano_ts: NanoTS => StartNanoTS;
        /// Not included, except for the last info.
        pub end_nano_ts: NanoTS => EndNanoTS;
        pub start_idx: isize => StartIdx;
        /// Not included.
        pub end_idx: isize => EndIdx;
    }
}

impl EDInfo {
    pub fn from_add_comment(comment: Comment) -> Self {
        EDInfo {
            op: ED_OP_ADD,
            sort_time: comment.sort_time,
            new_comment: Some(Box::new(comment)),
            orig_comment: None,
        }
    }

    pub fn from_delete_comment(comment_md5: CommentMD5) -> Self {
        EDInfo {
            op: ED_OP_DELETE,
            sort_time: comment_md5.sort_time,
            new_comment: None,
            orig_comment: Some(Box::new(comment_md5)),
        }
    }

    pub fn from_same_comment(new_comment: Comment, orig_comment_md5: CommentMD5) -> Self {
        EDInfo {
            op: ED_OP_SAME,
            sort_time: orig_comment_md5.sort_time,
            new_comment: Some(Box::new(new_comment)),
            orig_comment: Some(Box::new(orig_comment_md5)),
        }
    }
}

/// Must already guarantee that:
/// 1. `article_create_time` < all `orig_comments.sort_time`
/// 2. `article_mtime` >= all `orig_comments.sort_time`
/// 3. `orig_comments` are sorted by `sort_time`
/// 4. `new_comments` are sorted by the line-idx.
pub fn calc_ed_blocks(
    new_comments: Slice<Comment>,
    orig_comments: Slice<CommentMD5>,
    article_create_time: NanoTS,
    article_mtime: NanoTS,
) -> Slice<EDBlock> {
    if new_comments.is_empty() {
        return Slice::nil();
    }

    if orig_comments.is_empty() {
        return Slice::from(vec![EDBlock {
            new_comments: new_comments
                .into_iter()
                .map(EDInfo::from_add_comment)
                .collect(),
            orig_comments: Slice::nil(),
            start_nano_ts: article_create_time,
            end_nano_ts: article_mtime,
        }]);
    }

    let mut ed_infos = calc_ed_infos(new_comments, orig_comments);
    calc_ed_info_metas(&ed_infos, article_create_time, article_mtime)
        .iter()
        .map(|meta| meta.to_ed_block(&mut ed_infos))
        .collect()
}

pub(super) fn calc_ed_infos(
    new_comments: Slice<Comment>,
    orig_comments: Slice<CommentMD5>,
) -> Slice<EDInfo> {
    let ops = calc_ed_ops(&md5s(&new_comments), &orig_md5s(&orig_comments));
    to_ed_infos(&ops, new_comments, orig_comments)
}

pub(super) fn md5s(comments: &[Comment]) -> Vec<&str> {
    comments.iter().map(|each| each.md5.as_str()).collect()
}

pub(super) fn orig_md5s(comments: &[CommentMD5]) -> Vec<&str> {
    comments.iter().map(|each| each.md5.as_str()).collect()
}

/// The operations use up all of the comments, in their order.
pub(super) fn to_ed_infos(
    ops: &[EDOp],
    new_comments: Slice<Comment>,
    orig_comments: Slice<CommentMD5>,
) -> Slice<EDInfo> {
    const COVERED: &str = "the operations cover all comments";

    let mut new_comments = new_comments.into_iter();
    let mut orig_comments = orig_comments.into_iter();
    let mut next_new = || new_comments.next().expect(COVERED);
    let mut next_orig = || orig_comments.next().expect(COVERED);
    ops.iter()
        .map(|op| match *op {
            ED_OP_ADD => EDInfo::from_add_comment(next_new()),
            ED_OP_DELETE => EDInfo::from_delete_comment(next_orig()),
            _ => EDInfo::from_same_comment(next_new(), next_orig()),
        })
        .collect()
}

/// The runs between the comments that are the same.
pub(super) fn calc_ed_info_metas(
    ed_infos: &[EDInfo],
    start_nano_ts: NanoTS,
    end_nano_ts: NanoTS,
) -> Slice<EDInfoMeta> {
    let mut metas = Vec::new();
    let mut current_start_nano_ts = start_nano_ts;
    let mut current_start_idx = 0;
    let mut push = |start_nano_ts, end_nano_ts, start_idx: usize, end_idx: usize| {
        if start_idx != end_idx {
            metas.push(EDInfoMeta {
                start_nano_ts,
                end_nano_ts,
                start_idx: start_idx as isize,
                end_idx: end_idx as isize,
            });
        }
    };

    for (idx, each) in ed_infos.iter().enumerate() {
        if each.op == ED_OP_SAME {
            let orig_comment = each.orig_comment.as_ref();
            let sort_time = orig_comment
                .expect("a same info has both comments")
                .sort_time;
            push(current_start_nano_ts, sort_time, current_start_idx, idx);
            current_start_nano_ts = sort_time;
            current_start_idx = idx + 1;
        }
    }
    push(
        current_start_nano_ts,
        end_nano_ts,
        current_start_idx,
        ed_infos.len(),
    );
    metas.into()
}

impl EDInfoMeta {
    /// Moves the infos of the run out of the list.
    pub fn to_ed_block(&self, ed_infos: &mut [EDInfo]) -> EDBlock {
        let mut ed_block = EDBlock {
            start_nano_ts: self.start_nano_ts,
            end_nano_ts: self.end_nano_ts,
            ..EDBlock::default()
        };
        for each in &mut ed_infos[self.start_idx as usize..self.end_idx as usize] {
            match each.op {
                ED_OP_ADD => ed_block.new_comments.push(mem::take(each)),
                ED_OP_DELETE => ed_block.orig_comments.push(mem::take(each)),
                _ => {}
            }
        }
        ed_block
    }
}
