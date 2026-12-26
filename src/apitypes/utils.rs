use super::{FArticleID, FBoardID};
use crate::types::FRONTEND_PREFIX;

pub fn to_url(fboard_id: &FBoardID, farticle_id: &FArticleID) -> String {
    if fboard_id.0.is_empty() || farticle_id.0.is_empty() {
        return String::new();
    }
    let prefix = FRONTEND_PREFIX.get();
    format!("{prefix}/board/{fboard_id}/article/{farticle_id}")
}
