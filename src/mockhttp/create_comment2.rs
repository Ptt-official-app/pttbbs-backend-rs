use crate::pttbbs::api::{CreateCommentParams, CreateCommentResult};
use crate::pttbbs::types::Time4;

pub fn create_comment2(_params: &CreateCommentParams) -> CreateCommentResult {
    CreateCommentResult {content: b"\x1b[1;37m\xb1\xc0 \x1b[33mSYSOP\x1b[m\x1b[33m: test123                                                  \x1b[m 12/14 17:15\n".into(), mtime: Time4(1_607_937_324)}
}
