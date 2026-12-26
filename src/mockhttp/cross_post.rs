use crate::pttbbs::api::{CrossPostParams, CrossPostResult};
use crate::pttbbs::bbs::{ArticleID, ArticleSummary, BBoardID, UUserID};
use crate::pttbbs::ptttype::SUBJECT_FORWARD;
use crate::pttbbs::types::Time4;

pub fn cross_post(_params: &CrossPostParams) -> CrossPostResult {
    CrossPostResult { article_summary: Some(ArticleSummary {bboard_id: BBoardID::from("10_WhoAmI"), article_id: ArticleID::from("1VrooM21"), filename: "M.1607937174.A.081".into(), create_time: Time4(1_607_937_174), mtime: Time4(1_607_937_100), owner: UUserID::from("SYSOP"), class: b"\xc2\xe0".into(), full_title: b"Fw: [\xb4\xfa\xb8\xd5]this is a test".into(), real_title: b"this is a test".into(), subject_type: SUBJECT_FORWARD, ..Default::default()}), comment: b"\xa1\xb0 \x1b[1;32mSYSOP\x1b[0;32m:\xc2\xe0\xbf\xfd\xa6\xdc\xac\xdd\xaaO WhoAmI\x1b[m                                         12/14 04:12\r".into(), comment_mtime: Time4(1_607_937_174) }
}
