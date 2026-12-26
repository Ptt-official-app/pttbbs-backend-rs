use std::fs;

use super::FAVORITES_VERSION;
use crate::pttbbs::api::{WriteFavoritesParams, WriteFavoritesResult};
use crate::pttbbs::types::Time4;

/// Changes a file of the repository. Restore `.fav` from `.fav.orig` after the test, as Go does in
/// `api.UnsetIsTest`.
pub fn write_favorites(params: &WriteFavoritesParams) -> WriteFavoritesResult {
    let written = fs::write("testcase/home2/t/testUser2/.fav", &params.content[..]);
    written.expect("testcase/home2 is in the repository");
    let version = FAVORITES_VERSION.get() + 1;
    FAVORITES_VERSION.set(version);
    WriteFavoritesResult {
        mtime: Time4(1_234_567_892 + version),
    }
}
