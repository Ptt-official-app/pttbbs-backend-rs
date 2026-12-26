use super::N_BOARDS;
use crate::gocompat::error::Result;
use crate::schema::{BoardID, get_board_ids};

/// A page of all boards from `start_brdname` on, and where the next page starts, or an empty string
/// after the last one.
pub(super) async fn load_board_ids(start_brdname: &str) -> Result<(Vec<BoardID>, String)> {
    let board_ids = get_board_ids(start_brdname, false, N_BOARDS + 1, true).await?;
    let mut board_ids = board_ids.into_vec();

    let next_board_ids = board_ids.split_off(board_ids.len().min(N_BOARDS as usize));
    let next = next_board_ids.into_iter().next();
    Ok((board_ids, next.map(|next| next.brdname).unwrap_or_default()))
}
