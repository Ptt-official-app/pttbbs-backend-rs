use super::*;
use crate::dbcs::dbcs::Lines;
use crate::dbcs::testinit::setup_test;
use crate::go_test;
use crate::gocompat::{Bytes, GoString};
use crate::testutil::fixture::dbcs_var;

type ContentCase = (
    usize,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
);

/// The number of the article, the content md5, the ip, the host, the bbs and the signature md5.
#[rustfmt::skip]
const CASES: [ContentCase; 9] = [
    (0, "Y-TVLUfQ7X3ZmkNWBAk9yA", "172.18.0.1", "", "批踢踢 docker(pttdocker.test)", "2PKyrdISYcwwi0zBqNC-ww"),
    (1, "drA4l_UBKWaEMxEBg2qZ8w", "101.12.88.158", "臺灣", "批踢踢實業坊(ptt.cc)", "fedy_wwrsI0WaIYtxcaWUQ"),
    (2, "9EdTkvqJiqF5W-4bkVK9Uw", "172.18.0.1", "", "批踢踢 docker(pttdocker.test)", "2PKyrdISYcwwi0zBqNC-ww"),
    (3, "-M_XfQpEfjaOCd1HYznyVQ", "172.19.0.1", "", "批踢踢 docker(pttdocker.test)", "JxM9jx0VoUiceI-TjTbanQ"),
    (4, "MpnMgVtdAhQnf1f9wIH9EA", "172.22.0.1", "", "批踢踢 docker(pttdocker.test)", "2By-wvJx0g5Zb3YLET75Xg"),
    (5, "58yrYdHg3mX-I4WG3T4Ciw", "123.193.200.197", "臺灣", "批踢踢實業坊(ptt.cc)", "1lG3T4CLtCMV_XDTOt6rqg"),
    (6, "6sUPTY66DSnJCxeiJPUzuw", "223.138.218.62", "臺灣", "批踢踢實業坊(ptt.cc)", "0mwvGdNlr06vfEfF8K8s7w"),
    (7, "uy8-lWMYCSbrGcRgaj4Gqw", "115.43.83.245", "", "批踢踢實業坊(ptt.cc)", "LoYyhk9-5ed7MUbfkcpVWQ"),
    (8, "g9HPCGQWB4ZV0IOCmL2HUA", "163.27.69.176", "", "批踢踢實業坊(ptt.cc)", "-PyaAi9zz5BqP8iqQyUOPw"),
];

#[test]
fn test_parse_content_str() {
    let t = go_test!("TestParseContentStr");
    let _state = setup_test();
    for (n, content_md5, ip, host, bbs, signature_md5) in CASES {
        let file = format!("testutf8{n}");
        let bytes = |name: &str| -> Bytes { dbcs_var(&file, &format!("testUtf8{name}{n}")) };
        let filename: String = dbcs_var(&file, &format!("testUtf8Filename{n}"));
        t.run(&format!("{n}_{filename}"), || {
            let got = parse_content_str(&bytes("ContentAll"), "", true);

            let all: Lines = dbcs_var(&file, &format!("testUtf8Content{n}Utf8"));
            assert_eq!(got.content, all[4..].to_vec().into());
            assert_eq!(got.content_prefix, all[..4].to_vec().into());
            assert_eq!(got.content_md5, content_md5);
            assert_eq!(got.ip, ip);
            assert_eq!(got.host, host);
            assert_eq!(got.bbs, bbs);
            assert_eq!(got.signature_md5, signature_md5);
            assert_eq!(got.signature_dbcs, GoString::from(&bytes("Signature")[..]));
            assert_eq!(got.comments_dbcs, GoString::from(&bytes("Comment")[..]));
        });
    }
}
