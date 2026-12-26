use super::comment::parse_comments;
use super::first_comments::parse_first_comments;
use super::integrate_comments::integrate_comments;
use super::testinit::setup_test;
use crate::go_test;
use crate::gocompat::{Bytes, Slice};
use crate::pttbbs::bbs::{ArticleID, UUserID};
use crate::schema::{Comment, update_comments};
use crate::testutil::fixture::dbcs_var;
use crate::types::NanoTS;

#[test]
fn test_integrate_comments() {
    let t = go_test!("TestIntegrateComments");
    let _state = setup_test();
    let tests = [
        (6, 1581529604000000000, 1581628710000000000),
        (11, 1608551120000000000, 1608567097000000000),
        (14, 1616036734000000000, 1616123306000000000),
        (18, 1584668622000000000, 1584787002000000000),
        (19, 1516958302000000000, 1517273782000000000),
        (20, 1620276637000000000, 1620276637000000000),
    ];
    for (n, create_time, mtime) in tests {
        let file = format!("test{n}");
        let filename: String = dbcs_var(&file, &format!("testFilename{n}"));
        t.run_async(&format!("{n}_{filename}"), async {
            let article_id = ArticleID::from(file.as_str());
            let owner_id = UUserID::from("testOwner");
            let (create_time, mtime) = (NanoTS(create_time), NanoTS(mtime));
            let comment_dbcs: Bytes = dbcs_var(&file, &format!("testComment{n}"));
            let first = parse_first_comments(
                &"test".into(),
                &article_id,
                &owner_id,
                create_time,
                mtime,
                &comment_dbcs,
                "",
            )
            .await
            .unwrap();
            update_comments(&first.first_comments, NanoTS(1688888888000000000))
                .await
                .unwrap();

            let comments = parse_comments(&owner_id, &comment_dbcs, &comment_dbcs);
            let (new_comments, to_delete_comments) = integrate_comments(
                &"test".into(),
                &article_id,
                comments,
                create_time,
                mtime,
                false,
                true,
            )
            .await
            .unwrap();
            let expected: Slice<Comment> = dbcs_var(&file, &format!("testFullTheRestComments{n}"));
            assert_eq!(new_comments, expected);
            assert_eq!(to_delete_comments, Slice::nil());
        });
    }
}
