use crate::pttbbs::api::{EditArticleParams, EditArticleResult};
use crate::pttbbs::types::Time4;

pub fn edit_article_detail3(params: &EditArticleParams) -> EditArticleResult {
    EditArticleResult {
        mtime: Time4(1_623_511_858),
        content: {
            let lines: Vec<&[u8]> = params.content.iter().map(|line| &line[..]).collect();
            lines.join(&b'\n').into()
        },
        real_title: b"this is a test".into(),
        class: b"\xb4\xfa\xb8\xd5".into(),
        full_title: b"[\xb4\xfa\xb8\xd5] this is a test".into(),
    }
}
