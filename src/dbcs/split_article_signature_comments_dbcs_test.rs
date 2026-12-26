use crate::dbcs::split_article_signature_comments_dbcs::{
    split_article_signature_comments_dbcs, try_get_simple_signature_idxes,
};
use crate::dbcs::testinit::setup_test;
use crate::go_test;
use crate::gocompat::Bytes;
use crate::testutil::fixture::dbcs_var;

fn bytes(name: &str, n: usize) -> Bytes {
    dbcs_var(&format!("test{n}"), &format!("test{name}{n}"))
}

fn case_name(n: usize) -> String {
    let filename: String = dbcs_var(&format!("test{n}"), &format!("testFilename{n}"));
    format!("{n}_{filename}")
}

#[test]
fn test_split_article_signature_comments_dbcs() {
    let t = go_test!("Test_splitArticleSignatureCommentsDBCS");
    let _state = setup_test();
    for n in 0..=21 {
        t.run(&case_name(n), || {
            let content = bytes("ContentAll", n);
            let parts = split_article_signature_comments_dbcs(&content);
            let to_bytes = |text: Option<&[u8]>| Bytes::from(text.map(<[u8]>::to_vec));
            assert_eq!(Bytes::from(parts.article), bytes("Content", n));
            assert_eq!(to_bytes(parts.signature), bytes("Signature", n));
            assert_eq!(to_bytes(parts.comments), bytes("Comment", n));
        });
    }
}

#[test]
fn test_try_get_simple_signature_idxes() {
    let t = go_test!("Test_tryGetSimpleSignatureIdxes");
    let _state = setup_test();
    let tests: [&[usize]; 19] = [
        &[133],
        &[96],
        &[260],
        &[121],
        &[161],
        &[286],
        &[894, 1439],
        &[186],
        &[],
        &[1660],
        &[635],
        &[1514],
        &[752],
        &[335],
        &[3950],
        &[3228, 8988, 9980],
        &[315],
        &[453],
        &[291],
    ];
    for (n, expected) in tests.into_iter().enumerate() {
        t.run(&case_name(n), || {
            let idxes = try_get_simple_signature_idxes(&bytes("ContentAll", n));
            assert_eq!(idxes, expected);
        });
    }
}
