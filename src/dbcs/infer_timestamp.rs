use std::mem;

use super::config_vars::{COMMENT_STEP_DIFF_NANO_TS, COMMENT_STEP_DIFF2_NANO_TS};
use super::consts::*;
use super::edit_distance::{EDBlock, EDInfo};
use crate::pttbbs::ptttype::{COMMENT_TYPE_BASIC_DATE, COMMENT_TYPE_REPLY};
use crate::schema::Comment;
use crate::types::{
    CommentID, NanoTS, YEAR_NANO_TS, date_min_str_to_time, date_str_to_time, time_to_nano_ts,
    to_reply_id,
};

/// What the date of a comment says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum InferTimestampType {
    Invalid,
    Ymdhm,
    Ymd,
}

impl InferTimestampType {
    /// How far a comment may be before the one it follows and still belong to the same time. A
    /// date alone is less exact.
    fn step_diff(self) -> NanoTS {
        if self == InferTimestampType::Ymd {
            COMMENT_STEP_DIFF2_NANO_TS.get()
        } else {
            COMMENT_STEP_DIFF_NANO_TS.get()
        }
    }
}

/// Sets the times of the new comments. Returns the number of blocks that have usable times.
pub fn infer_timestamp(
    ed_blocks: &mut [EDBlock],
    is_forward_only: bool,
    is_last_align_end_nano_ts: bool,
    article_create_time: NanoTS,
) -> usize {
    let n_blocks = ed_blocks.len();
    for (idx, each) in ed_blocks.iter_mut().enumerate() {
        let is_align_end_nano_ts = is_last_align_end_nano_ts && idx == n_blocks - 1;
        let n_before = each.new_comments.len();
        if n_before == 0 {
            continue;
        }
        each.infer_timestamp(article_create_time, is_forward_only, is_align_end_nano_ts);
        let n_after = each.new_comments.len();
        if n_after == 0 {
            return idx;
        }
        if n_after < n_before {
            return idx + 1;
        }
    }
    n_blocks
}

fn new_comment(ed_info: &mut EDInfo) -> &mut Comment {
    ed_info
        .new_comment
        .as_mut()
        .expect("the infos of new comments have the comment")
}

impl EDBlock {
    ///  1. `orig_comments` are sorted between `start_nano_ts` and `end_nano_ts`
    ///  2. It's possible that the `new_comments` are with out-of-range time.
    ///  3. It's possible that multiple comments shares the same date-str,
    ///     but we still need some way to make the timestamp unique.
    ///  4. The time from `orig_comments` should not be moved.
    ///
    /// The new comments in between original comments are replies, comments that are newer than
    /// the deleted ones, or what the owner accidentally edited. We do not map them to the deleted
    /// comments, to simplify the mapping sequence.
    pub fn infer_timestamp(
        &mut self,
        article_create_time: NanoTS,
        is_forward_only: bool,
        is_last_align_end_nano_ts: bool,
    ) {
        if self.new_comments.is_empty() {
            return;
        }

        let next_idx = self.forward_infer_ts(article_create_time);
        if is_forward_only {
            let is_complete = next_idx == self.new_comments.len();
            let mut new_comments = mem::take(&mut self.new_comments).into_vec();
            new_comments.truncate(next_idx);
            self.new_comments = new_comments.into();
            if is_last_align_end_nano_ts && is_complete {
                self.align_end_nano_ts();
            }
            return;
        }

        self.backward_infer_ts(next_idx, is_last_align_end_nano_ts);
    }

    pub fn align_end_nano_ts(&mut self) {
        let end_nano_ts = self.end_nano_ts;
        let Some(last_comment) = self.new_comments.last_mut().map(new_comment) else {
            return;
        };
        if last_comment.the_type.0 > COMMENT_TYPE_BASIC_DATE.0 {
            return;
        }

        let year = end_nano_ts.to_time().year();
        let (mut create_time, infer_type) =
            infer_ts_with_year(last_comment.the_date.as_bytes(), year);

        let the_diff = end_nano_ts - create_time;
        let infer_diff = if infer_type == InferTimestampType::Ymd {
            COMMENT_DIFF2_ALIGN_END_NANO_TS
        } else {
            COMMENT_DIFF_ALIGN_END_NANO_TS
        };
        if the_diff > NanoTS(-COMMENT_DIFF_ALIGN_END_NANO_TS.0) && the_diff < infer_diff {
            create_time = end_nano_ts;
        }

        let mut sort_time = create_time;
        if create_time > end_nano_ts {
            sort_time = end_nano_ts;
            create_time = last_comment.create_time;
        }

        last_comment.create_time = create_time;
        last_comment.set_sort_time(sort_time);
    }

    /// Returns the index of the first comment that is too long after the article.
    pub fn forward_infer_ts(&mut self, article_create_time: NanoTS) -> usize {
        let end_nano_ts = self.end_nano_ts;
        let total = self.new_comments.len();
        let mut pre_nano_ts = self.start_nano_ts;
        let mut pre_comment_id: Option<CommentID> = None;

        for (idx, each) in self.new_comments.iter_mut().enumerate() {
            let comment = new_comment(each);
            let sort_time = comment.sort_time;
            if sort_time != NanoTS(0) && sort_time > pre_nano_ts && sort_time < end_nano_ts {
                pre_nano_ts = sort_time;
                continue;
            }

            if comment.the_type == COMMENT_TYPE_REPLY {
                let mut the_nano_ts = pre_nano_ts + REPLY_STEP_NANO_TS;
                if comment.create_time == NanoTS(0) {
                    comment.create_time = the_nano_ts;
                }
                if the_nano_ts >= end_nano_ts {
                    the_nano_ts =
                        forward_exceeding_end_nano_ts(idx, total, pre_nano_ts, end_nano_ts);
                }
                if let Some(pre_comment_id) = &pre_comment_id {
                    comment.comment_id = to_reply_id(pre_comment_id);
                }
                comment.set_sort_time(the_nano_ts);
            } else {
                let mut sort_nano_ts = sort_time;
                let mut create_nano_ts = comment.create_time;
                if sort_nano_ts <= pre_nano_ts {
                    let current_year = pre_nano_ts.to_time().year();
                    (sort_nano_ts, create_nano_ts) = forward_infer_ts_with_year(
                        comment.the_date.as_bytes(),
                        current_year,
                        pre_nano_ts,
                    );
                }
                if sort_nano_ts >= end_nano_ts {
                    sort_nano_ts =
                        forward_exceeding_end_nano_ts(idx, total, pre_nano_ts, end_nano_ts);
                }
                if sort_nano_ts >= article_create_time + YEAR_NANO_TS {
                    return idx;
                }
                comment.set_sort_time(sort_nano_ts);
                if comment.create_time == NanoTS(0) {
                    comment.create_time = create_nano_ts;
                }
            }

            pre_nano_ts = comment.sort_time;
            pre_comment_id = Some(comment.comment_id.clone());
        }
        total
    }

    /// Sets the times from the last comment back to `next_idx`, then those of the replies.
    pub fn backward_infer_ts(&mut self, next_idx: usize, is_align_end_nano_ts: bool) {
        let end_nano_ts = self.end_nano_ts;
        let total = self.new_comments.len();
        let start_nano_ts = match next_idx {
            0 => self.start_nano_ts,
            _ => new_comment(&mut self.new_comments[next_idx - 1]).sort_time,
        };
        let mut current_nano_ts = end_nano_ts;

        for idx in (next_idx..total).rev() {
            let comment = new_comment(&mut self.new_comments[idx]);
            let sort_time = comment.sort_time;
            if sort_time != NanoTS(0) && sort_time > current_nano_ts && sort_time < end_nano_ts {
                current_nano_ts = sort_time;
                continue;
            }
            if comment.the_type == COMMENT_TYPE_REPLY {
                continue;
            }

            let mut sort_nano_ts = sort_time;
            let mut create_nano_ts = comment.create_time;
            if sort_nano_ts == NanoTS(0) || sort_nano_ts >= current_nano_ts {
                let current_year = current_nano_ts.to_time().year();
                (sort_nano_ts, create_nano_ts) = backward_infer_ts_with_year(
                    comment.the_date.as_bytes(),
                    current_year,
                    current_nano_ts,
                );
            }
            if sort_nano_ts <= start_nano_ts {
                sort_nano_ts =
                    backward_exceeding_start_nano_ts(idx, current_nano_ts, start_nano_ts);
            }

            comment.set_sort_time(sort_nano_ts);
            if comment.create_time == NanoTS(0) {
                comment.create_time = create_nano_ts;
            }
            current_nano_ts = comment.sort_time;
        }

        self.infer_ts_of_replies(next_idx, start_nano_ts);
        if is_align_end_nano_ts {
            self.align_end_nano_ts();
        }
    }

    /// A reply comes right after the comment before it.
    fn infer_ts_of_replies(&mut self, next_idx: usize, start_nano_ts: NanoTS) {
        let mut current_nano_ts = start_nano_ts;
        let mut pre_comment_id: Option<CommentID> = None;
        for idx in next_idx..self.new_comments.len() {
            let end_nano_ts = match self.new_comments.get_mut(idx + 1) {
                Some(next) => new_comment(next).sort_time,
                None => self.end_nano_ts,
            };
            let comment = new_comment(&mut self.new_comments[idx]);
            if comment.the_type == COMMENT_TYPE_REPLY {
                let mut the_nano_ts = current_nano_ts + REPLY_STEP_NANO_TS;
                if comment.create_time == NanoTS(0) {
                    comment.create_time = the_nano_ts;
                }
                if the_nano_ts >= end_nano_ts {
                    the_nano_ts =
                        forward_exceeding_end_nano_ts(idx, idx + 1, current_nano_ts, end_nano_ts);
                }
                comment.comment_id = pre_comment_id.as_ref().map(to_reply_id).unwrap_or_default();
                comment.set_sort_time(the_nano_ts);
            }
            current_nano_ts = comment.sort_time;
            pre_comment_id = Some(comment.comment_id.clone());
        }
    }
}

/// `n` steps that keep comments apart where the exact time is not known.
fn exceed_nano_ts(n: usize) -> NanoTS {
    NanoTS((n as i64).wrapping_mul(COMMENT_EXCEED_NANO_TS.0))
}

fn middle(a: NanoTS, b: NanoTS) -> NanoTS {
    NanoTS((a + b).0 / 2)
}

pub(super) fn forward_exceeding_end_nano_ts(
    idx: usize,
    total: usize,
    current_nano_ts: NanoTS,
    end_nano_ts: NanoTS,
) -> NanoTS {
    let nano_ts = end_nano_ts - exceed_nano_ts(total - idx);
    if nano_ts < current_nano_ts {
        return middle(current_nano_ts, end_nano_ts);
    }
    nano_ts
}

pub(super) fn backward_exceeding_start_nano_ts(
    idx: usize,
    current_nano_ts: NanoTS,
    start_nano_ts: NanoTS,
) -> NanoTS {
    let nano_ts = start_nano_ts + exceed_nano_ts(idx + 1);
    if nano_ts >= current_nano_ts {
        return middle(current_nano_ts, start_nano_ts);
    }
    nano_ts
}

/// The sort time and the create time.
pub(super) fn forward_infer_ts_with_year(
    the_date: &[u8],
    year: i64,
    start_nano_ts: NanoTS,
) -> (NanoTS, NanoTS) {
    let (mut sort_nano_ts, infer_type) = infer_ts_with_year(the_date, year);
    let mut create_nano_ts = sort_nano_ts;

    if sort_nano_ts <= start_nano_ts {
        if start_nano_ts - sort_nano_ts < infer_type.step_diff() {
            sort_nano_ts = start_nano_ts + COMMENT_STEP_NANO_TS;
        } else {
            (sort_nano_ts, _) = infer_ts_with_year(the_date, year + 1);
            create_nano_ts = sort_nano_ts;
        }
    }
    if sort_nano_ts <= start_nano_ts {
        sort_nano_ts = start_nano_ts + COMMENT_STEP_NANO_TS;
    }
    if create_nano_ts == NanoTS(0) {
        create_nano_ts = sort_nano_ts;
    }
    (sort_nano_ts, create_nano_ts)
}

/// The sort time and the create time.
pub(super) fn backward_infer_ts_with_year(
    the_date: &[u8],
    year: i64,
    end_nano_ts: NanoTS,
) -> (NanoTS, NanoTS) {
    let (mut create_nano_ts, infer_type) = infer_ts_with_year(the_date, year);
    let mut sort_nano_ts = create_nano_ts + COMMENT_BACKWARD_OFFSET_NANO_TS;

    if sort_nano_ts >= end_nano_ts {
        if sort_nano_ts - end_nano_ts < infer_type.step_diff() {
            sort_nano_ts = end_nano_ts - COMMENT_STEP_NANO_TS;
        } else {
            (create_nano_ts, _) = infer_ts_with_year(the_date, year - 1);
            sort_nano_ts = create_nano_ts + COMMENT_BACKWARD_OFFSET_NANO_TS;
        }
    }

    let is_unknown = sort_nano_ts == COMMENT_BACKWARD_OFFSET_NANO_TS;
    if is_unknown || sort_nano_ts >= end_nano_ts {
        sort_nano_ts = end_nano_ts - COMMENT_STEP_NANO_TS;
    }
    if create_nano_ts == NanoTS(0) {
        create_nano_ts = sort_nano_ts;
    }
    (sort_nano_ts, create_nano_ts)
}

/// `the_date` is `MM/DD hh:mm`, or `MM/DD` in old comments.
pub(super) fn infer_ts_with_year(the_date: &[u8], year: i64) -> (NanoTS, InferTimestampType) {
    // A date with invalid UTF-8 is not a date.
    let the_date = str::from_utf8(the_date).unwrap_or_default();
    let the_date_with_year = format!("{year}/{the_date}");
    if let Ok(the_time) = date_min_str_to_time(&the_date_with_year) {
        return (time_to_nano_ts(the_time), InferTimestampType::Ymdhm);
    }
    if let Ok(the_time) = date_str_to_time(&the_date_with_year) {
        return (time_to_nano_ts(the_time), InferTimestampType::Ymd);
    }
    (NanoTS(0), InferTimestampType::Invalid)
}
