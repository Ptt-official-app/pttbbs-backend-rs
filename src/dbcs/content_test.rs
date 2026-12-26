use super::*;
use crate::dbcs::content::parse_ip_host_bbs0;
use crate::dbcs::dbcs::Lines;
use crate::dbcs::testinit::setup_test;
use crate::go_test;
use crate::gocompat::Bytes;
use crate::testutil::fixture::dbcs_var;

type ContentCase = (
    usize,
    bool,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
);

/// The number of the article, whether it has a header of four lines, the content md5, the ip, the
/// host, the bbs and the signature md5.
#[rustfmt::skip]
const CASES: [ContentCase; 22] = [
    (0, true, "OH8piMm-mPtCLwSJa3QmsQ", "172.18.0.1", "", "批踢踢 docker(pttdocker.test)", "3Y6qKQU-r-Tl9gf2Gk0r3w"),
    (1, true, "Gs6Ppca4-OYxHUGYqxj-NA", "172.18.0.1", "", "批踢踢 docker(pttdocker.test)", "3Y6qKQU-r-Tl9gf2Gk0r3w"),
    (2, true, "j7h-dTQQaxjE9Nhlf0HJLg", "172.19.0.1", "", "批踢踢 docker(pttdocker.test)", "KTh3YC3vYsrqRfCgzKHOSw"),
    (3, true, "L6QISYJFt-Y5g4Thl-roaw", "172.22.0.1", "", "批踢踢 docker(pttdocker.test)", "tAeApguVSsnkqWWZlrdEmg"),
    (4, true, "riiRuKCZzG0gAGpQiq4GJA", "172.22.0.1", "", "批踢踢 docker(pttdocker.test)", "tAeApguVSsnkqWWZlrdEmg"),
    (5, true, "w-zS9i1tkPlPrJA5Xcnb2g", "128.211.200.242", "", "批踢踢實業坊(ptt.csie.ntu.edu.tw)", "3_sDciyphzUMnvY-mj0LFg"),
    (6, true, "aWhyR589muapoSYPqdtTFg", "110.50.185.154", "臺灣", "批踢踢實業坊(ptt.cc)", "LQsvJ759e9HPG_xh_6olNQ"),
    (7, true, "D4gKa2HsRHIdzaoMGiiYug", "140.112.29.66", "", "批踢踢實業坊(ptt.csie.ntu.edu.tw)", "SjpbD2MHrOFYMFlsjvOlwg"),
    (8, false, "mOYvLUjoHU8PJLAyex4SkA", "", "", "", ""),
    (9, true, "AqsdMP43OqLyZo-MTrdWZg", "150.117.235.183", "臺灣", "批踢踢實業坊(ptt.cc)", "UI5darPb5Ru_rH_idf5IFg"),
    (10, true, "rJ2VkdnDw6mjwoeSrS837g", "140.112.217.57", "臺灣", "批踢踢實業坊(ptt.cc)", "mXwfm61PZ4-oxKslesLY0Q"),
    (11, true, "IKCj3KzpwP5pcJxOAPNDNQ", "49.216.65.39", "臺灣", "批踢踢實業坊(ptt.cc)", "KaENtKOzIRMWsNrLSF3R_w"),
    (12, true, "kQ8iQFTH15-9dixhSqAO7g", "111.251.58.111", "臺灣", "批踢踢實業坊(ptt.cc)", "32-ergj_D5G3Pv7azq1Fyg"),
    (13, true, "6sFGDlIC8gctuY5ahR829g", "stego", "", "批踢踢實業坊(ptt.csie.ntu.edu.tw)", "AUDBK6ixGaj43AQXqMrhdw"),
    (14, false, "L8LiexpRIrCfD1m__KuGew", "111.249.44.44", "臺灣", "批踢踢實業坊(ptt.cc)", "YZ0L3oByrUV7-OXE9o1OkQ"),
    (15, true, "ElYeuWMaZ5Vo7fdXk4kPfw", "36.226.170.211", "", "批踢踢實業坊(ptt.cc)", "AJBO2K8Q2picE5Euph8UBg"),
    (16, true, "CG-Fa1c4E4yKvf0e23Pg_g", "58.152.169.221", "香港", "批踢踢實業坊(ptt.cc)", "-khF0C89ne2bmKTWIT-A0g"),
    (17, true, "zXTRiGFwsgepwULPGCUt0w", "123.193.200.197", "臺灣", "批踢踢實業坊(ptt.cc)", "abiQ2PiIZv9bOWdmOsg6_Q"),
    (18, true, "FFaS_50LzpBooGnuP1mBCQ", "223.138.218.62", "臺灣", "批踢踢實業坊(ptt.cc)", "E5VZd0u4z7BMm7jpzvRmiQ"),
    (19, true, "McF9ijfsh-bsr8OJGzqgOg", "115.43.83.245", "", "批踢踢實業坊(ptt.cc)", "pb5CrQyA7VIojpebuMeSFg"),
    (20, true, "I9JnkkDkbah8LQkK-1tRJg", "101.12.88.158", "臺灣", "批踢踢實業坊(ptt.cc)", "xPzHbdq9WmLIs6j7JxPaeg"),
    (21, false, "jfVd5FMVdmAZgsYmwZl4-w", "38.42.83.243", "美國", "批踢踢實業坊(ptt.cc)", "A9m3UpvVECdbZp3rppyRYw"),
];

#[test]
fn test_parse_content() {
    let t = go_test!("TestParseContent");
    let _state = setup_test();
    for (n, has_prefix, content_md5, ip, host, bbs, signature_md5) in CASES {
        let file = format!("test{n}");
        let bytes = |name: &str| -> Bytes { dbcs_var(&file, &format!("test{name}{n}")) };
        let filename: String = dbcs_var(&file, &format!("testFilename{n}"));
        t.run(&format!("{n}_{filename}"), || {
            let got = parse_content(&bytes("ContentAll"), "");

            let all: Lines = dbcs_var(&file, &format!("testContent{n}Utf8"));
            let (prefix, content) = if has_prefix {
                (all[..4].to_vec().into(), all[4..].to_vec().into())
            } else {
                (Lines::nil(), all)
            };
            assert_eq!(got.content, content);
            assert_eq!(got.content_prefix, prefix);
            assert_eq!(got.content_md5, content_md5);
            assert_eq!(got.ip, ip);
            assert_eq!(got.host, host);
            assert_eq!(got.bbs, bbs);
            assert_eq!(got.signature_md5, signature_md5);
            assert_eq!(got.signature_dbcs, bytes("Signature"));
            assert_eq!(got.comments_dbcs, bytes("Comment"));
        });
    }
}

#[test]
fn test_parse_ip_host_bbs0() {
    // The Go test has no cases.
    let _t = go_test!("Test_parseIPHostBBS0");
    for (text, ip, host) in [
        ("1.2.3.4", "1.2.3.4", ""),
        (" 1.2.3.4 (臺灣)", "1.2.3.4", "臺灣"),
        ("1.2.3.4 (臺灣", "1.2.3.4", "臺灣"),
    ] {
        assert_eq!(
            parse_ip_host_bbs0(text.as_bytes()),
            (ip.into(), host.into())
        );
    }
}
