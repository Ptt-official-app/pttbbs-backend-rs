//! The shortest way to turn one list of md5s into another one by adding and deleting.

use super::edit_distance::{ED_OP_ADD, ED_OP_DELETE, ED_OP_SAME, EDOp};

/// Caps the full DP matrix (`i32`, about 16MB). Larger inputs (long threads whose first comment
/// changed) use the linear-space Hirschberg instead of exhausting memory.
pub(super) const MAX_ED_DP_CELLS: usize = 4 * 1024 * 1024;

/// Comments are append-mostly, so the common prefix is peeled off before the O(N*M) DP.
/// Backtracking walks from the end and prefers add/delete over same, which pairs the
/// earliest candidates; this is why only the prefix (not the suffix) is trimmed: it
/// yields exactly the same operations as running the DP on the whole lists.
pub(super) fn calc_ed_ops(new_md5s: &[&str], orig_md5s: &[&str]) -> Vec<EDOp> {
    let n_prefix = new_md5s
        .iter()
        .zip(orig_md5s)
        .take_while(|(new, orig)| new == orig)
        .count();
    let new_tail = &new_md5s[n_prefix..];
    let orig_tail = &orig_md5s[n_prefix..];

    let mut ops = vec![ED_OP_SAME; n_prefix];
    if new_tail.is_empty() || orig_tail.is_empty() {
        append_deletes(&mut ops, orig_tail.len());
        append_adds(&mut ops, new_tail.len());
    } else if new_tail.len() * orig_tail.len() > MAX_ED_DP_CELLS {
        append_linear_space_ed_ops(&mut ops, new_tail, orig_tail);
    } else {
        let score_mat = calc_edit_distance(new_tail, orig_tail);
        ops.extend(calc_edit_distance_backtracking(
            &score_mat, new_tail, orig_tail,
        ));
    }
    ops
}

fn append_deletes(ops: &mut Vec<EDOp>, n: usize) {
    ops.extend(std::iter::repeat_n(ED_OP_DELETE, n));
}

fn append_adds(ops: &mut Vec<EDOp>, n: usize) {
    ops.extend(std::iter::repeat_n(ED_OP_ADD, n));
}

/// Hirschberg: the same minimal number of add/delete as the full DP, with O(M) memory.
/// Ties may pair different duplicated MD5s than [`calc_edit_distance_backtracking`],
/// which is acceptable since this only runs when the full DP does not fit in
/// [`MAX_ED_DP_CELLS`].
pub(super) fn append_linear_space_ed_ops(
    ops: &mut Vec<EDOp>,
    new_md5s: &[&str],
    orig_md5s: &[&str],
) {
    let mut forward = vec![0; orig_md5s.len() + 1];
    let mut backward = vec![0; orig_md5s.len() + 1];
    append_hirschberg_ed_ops(ops, new_md5s, orig_md5s, &mut forward, &mut backward);
}

/// `forward` and `backward` are scratch rows for at least `orig_md5s.len() + 1` numbers;
/// they are free to reuse in the recursion once the split is found.
fn append_hirschberg_ed_ops(
    ops: &mut Vec<EDOp>,
    new_md5s: &[&str],
    orig_md5s: &[&str],
    forward: &mut [i32],
    backward: &mut [i32],
) {
    if new_md5s.is_empty() || orig_md5s.is_empty() {
        append_deletes(ops, orig_md5s.len());
        append_adds(ops, new_md5s.len());
        return;
    }
    if let [new_md5] = new_md5s {
        append_single_new_ed_ops(ops, new_md5, orig_md5s);
        return;
    }

    let (new_before, new_after) = new_md5s.split_at(new_md5s.len() / 2);
    let n_scores = orig_md5s.len() + 1;
    calc_lcs_forward_row(new_before, orig_md5s, &mut forward[..n_scores]);
    calc_lcs_backward_row(new_after, orig_md5s, &mut backward[..n_scores]);

    let score = |idx: usize| forward[idx] + backward[idx];
    let first_best = |best, idx| if score(idx) > score(best) { idx } else { best };
    let split = (1..n_scores).fold(0, first_best);

    let (orig_before, orig_after) = orig_md5s.split_at(split);
    append_hirschberg_ed_ops(ops, new_before, orig_before, forward, backward);
    append_hirschberg_ed_ops(ops, new_after, orig_after, forward, backward);
}

fn append_single_new_ed_ops(ops: &mut Vec<EDOp>, new_md5: &str, orig_md5s: &[&str]) {
    match orig_md5s.iter().position(|each| *each == new_md5) {
        Some(idx_same) => {
            append_deletes(ops, idx_same);
            ops.push(ED_OP_SAME);
            append_deletes(ops, orig_md5s.len() - idx_same - 1);
        }
        None => {
            append_deletes(ops, orig_md5s.len());
            ops.push(ED_OP_ADD);
        }
    }
}

/// Sets `row[j]` to the length of the LCS of `new_md5s` and `orig_md5s[..j]`.
fn calc_lcs_forward_row(new_md5s: &[&str], orig_md5s: &[&str], row: &mut [i32]) {
    row.fill(0);
    for new_md5 in new_md5s {
        let mut diag = 0;
        for (idx, orig_md5) in orig_md5s.iter().enumerate() {
            let up = row[idx + 1];
            row[idx + 1] = if new_md5 == orig_md5 {
                diag + 1
            } else {
                up.max(row[idx])
            };
            diag = up;
        }
    }
}

/// Sets `row[j]` to the length of the LCS of `new_md5s` and `orig_md5s[j..]`.
fn calc_lcs_backward_row(new_md5s: &[&str], orig_md5s: &[&str], row: &mut [i32]) {
    row.fill(0);
    for new_md5 in new_md5s.iter().rev() {
        let mut diag = 0;
        for (idx, orig_md5) in orig_md5s.iter().enumerate().rev() {
            let down = row[idx];
            row[idx] = if new_md5 == orig_md5 {
                diag + 1
            } else {
                down.max(row[idx + 1])
            };
            diag = down;
        }
    }
}

/// `score_mat[i][j]` is the number of adds and deletes between the first `i` new md5s and the
/// first `j` original ones.
pub(super) fn calc_edit_distance(new_md5s: &[&str], orig_md5s: &[&str]) -> Vec<Vec<i32>> {
    let mut score_mat = Vec::with_capacity(new_md5s.len() + 1);
    let mut previous: Vec<i32> = (0..=orig_md5s.len() as i32).collect();
    for new_md5 in new_md5s {
        let mut scores = Vec::with_capacity(orig_md5s.len() + 1);
        let mut left = previous[0] + 1;
        scores.push(left);
        for (idx, orig_md5) in orig_md5s.iter().enumerate() {
            let mut score = left.min(previous[idx + 1]) + 1;
            if new_md5 == orig_md5 {
                score = score.min(previous[idx]);
            }
            scores.push(score);
            left = score;
        }
        score_mat.push(previous);
        previous = scores;
    }
    score_mat.push(previous);
    score_mat
}

/// Walks from the last cell of the scores of the md5s to the first one.
pub(super) fn calc_edit_distance_backtracking(
    score_mat: &[Vec<i32>],
    new_md5s: &[&str],
    orig_md5s: &[&str],
) -> Vec<EDOp> {
    let mut current_new = new_md5s.len();
    let mut current_orig = orig_md5s.len();
    let mut ops = Vec::with_capacity(current_new + current_orig);
    while current_new > 0 || current_orig > 0 {
        let previous_score = score_mat[current_new][current_orig] - 1;
        if current_new > 0 && score_mat[current_new - 1][current_orig] == previous_score {
            ops.push(ED_OP_ADD);
            current_new -= 1;
        } else if current_orig > 0 && score_mat[current_new][current_orig - 1] == previous_score {
            ops.push(ED_OP_DELETE);
            current_orig -= 1;
        } else {
            ops.push(ED_OP_SAME);
            current_new -= 1;
            current_orig -= 1;
        }
    }
    ops.reverse();
    ops
}
