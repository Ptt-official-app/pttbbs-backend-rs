use crate::pttbbs::api::{EditArticleParams, EditArticleResult};
use crate::pttbbs::types::Time4;

pub fn edit_article_detail2(_params: &EditArticleParams) -> EditArticleResult {
    EditArticleResult {mtime: Time4(1_583_511_858), content: b"\xb4\xfa\xb8\xd50\r\n\xb4\xfa\xb8\xd51\r\n\n--\n\xa1\xb0 \xb5o\xabH\xaf\xb8: \xa7\xe5\xbd\xf0\xbd\xf0 docker(pttdocker.test), \xa8\xd3\xa6\xdb: 172.22.0.1\n\xa1\xb0 \xbds\xbf\xe8: SYSOP (127.0.0.1), 03/07/2020 00:24:18\r\n".into(), real_title: b"this is a test".into(), class: b"\xb4\xfa\xb8\xd5".into(), full_title: b"[\xb4\xfa\xb8\xd5] this is a test".into()}
}
