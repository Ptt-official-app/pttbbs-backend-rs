use super::config_vars::{COMMENT_STEP_DIFF_NANO_TS, COMMENT_STEP_DIFF2_NANO_TS};
use super::first_comments::{parse_first_comments, split_first_comments};
use super::testinit::setup_test;
use crate::go_test;
use crate::gocompat::{Bytes, Slice};
use crate::schema::{Comment, update_comments};
use crate::testutil::fixture::dbcs_var;
use crate::types::{NanoTS, TS_TO_NANO_TS};

fn bytes(name: &str, n: usize) -> Bytes {
    dbcs_var(&format!("test{n}"), &format!("test{name}{n}"))
}

fn case_name(n: usize) -> String {
    let filename: String = dbcs_var(&format!("test{n}"), &format!("testFilename{n}"));
    format!("{n}_{filename}")
}

fn to_bytes(text: Option<&[u8]>) -> Bytes {
    text.map(<[u8]>::to_vec).into()
}

/// Restores the config when it is dropped.
struct StepDiffs(NanoTS, NanoTS);

impl StepDiffs {
    fn two_weeks() -> Self {
        let step_diff = NanoTS(2 * 7 * 86400 * TS_TO_NANO_TS.0);
        StepDiffs(
            COMMENT_STEP_DIFF_NANO_TS.replace(step_diff),
            COMMENT_STEP_DIFF2_NANO_TS.replace(step_diff),
        )
    }
}

impl Drop for StepDiffs {
    fn drop(&mut self) {
        COMMENT_STEP_DIFF_NANO_TS.set(self.0);
        COMMENT_STEP_DIFF2_NANO_TS.set(self.1);
    }
}

type FirstCommentsCase = (
    usize,
    &'static str,
    &'static str,
    i64,
    i64,
    i64,
    &'static str,
    &'static str,
);

/// The number of the article, the end of the test name, the article id, the time of the article,
/// its last change and the update of the comments in seconds, the end of the name of the variable
/// with the first comments, and their md5.
#[rustfmt::skip]
const CASES: [FirstCommentsCase; 24] = [
    (0, "", "test", 1607202237, 1607802720, 1607802730, "0", "lUNLzf4Qpeos8HBS676eWg"),
    (0, ":repeat", "test", 1607202237, 1607802720, 1607802740, "", "lUNLzf4Qpeos8HBS676eWg"),
    (0, "", "test01", 1607202237, 1607802690, 1607802730, "01", "lUNLzf4Qpeos8HBS676eWg"),
    (0, ":2021", "test02", 1607202237, 1639338720, 1607802740, "02", "lUNLzf4Qpeos8HBS676eWg"),
    (1, "", "test1", 1607250193, 1607802780, 1607802790, "1", "WVuJu6yziL3Xw0LCXoIXVw"),
    (2, "", "test2", 1607983972, 1607983972, 1607802790, "2", ""),
    (3, "", "test3", 1608433078, 1608433078, 1608433078, "3", ""),
    (4, "", "test4", 1608388504, 1608388624, 1608435524, "4", "3fjMk__1yvzpuEgq8jfdmg"),
    (5, "", "test5", 1048928980, 1048928980, 1608435524, "5", "gQUbzCzxvt83giSwqT4odw"),
    (6, "", "test6", 1581529604, 1581628710, 1608435524, "6", "rbq5acSoZFqWxpyORdI93Q"),
    (7, "", "test7", 1049092184, 1049092244, 1608435524, "7", "ohOkfXXoey16NGhqsEvWBg"),
    (8, "", "test8", 1419202243, 1419202834, 1608435524, "8", "jYSd2b4ScDh1JXFhy4yUHw"),
    (9, "", "test9", 1608360368, 1608375447, 1608435524, "9", "suLbbfMSixdaM_j2dZj9Aw"),
    (10, "", "test10", 1607503629, 1607624123, 1608435524, "10", "BLKFYC7nlC3i_GH8jBpf5w"),
    (11, "", "test11", 1608551120, 1608567097, 1688435524, "11", "AYuuWvrS1A7fz6dmcQQwIg"),
    (12, "", "test12", 1608548064, 1608566424, 1688435524, "12", "hmB8dp37sWvtvooMvgItOA"),
    (13, "", "test13", 1037679701, 1037679702, 1688435524, "13", "GggVUAiHZqVwe5ck0uOw8w"),
    (14, "", "test14", 1616036734, 1616123306, 1688435524, "14", "Do-tp_iSyqBDw2iISeo86g"),
    (15, "", "test15", 1466655288, 1469169588, 1688435524, "15", "i-aQp775L_hMxPVqnaqJRw"),
    (16, "", "test16", 1583484543, 1586091103, 1688435524, "16", "E812lmz5JJfJsEIFsFOYIw"),
    (17, "", "test17", 1618064338, 1618064339, 1688435524, "17", "LpgHzpQMcdSiT6sOoX-F-g"),
    (18, "", "test18", 1584668622, 1584787002, 1688435524, "18", "vMNTfs4ySxG0pglHqsGfzg"),
    (19, "", "test19", 1516958302, 1517273782, 1688435524, "19", "JgrCKJjnw7GYaBXAbkD0uA"),
    (20, "", "test20", 1621089154, 1622153366, 1688435524, "20", "-g3s5iLyigT7iVzqA7K4LQ"),
];

#[test]
fn test_parse_first_comments() {
    let t = go_test!("TestParseFirstComments");
    let _state = setup_test();
    for (n, suffix, article_id, create_time, mtime, update_time, expected, expected_md5) in CASES {
        t.run_async(&(case_name(n) + suffix), async {
            let _step_diffs = (n == 20).then(StepDiffs::two_weeks);
            let seconds = |seconds: i64| NanoTS(seconds * TS_TO_NANO_TS.0);
            let comments_dbcs = bytes("Comment", n);

            let got = parse_first_comments(
                &"test".into(),
                &article_id.into(),
                &"testOwner".into(),
                seconds(create_time),
                seconds(mtime),
                &comments_dbcs,
                "",
            )
            .await
            .unwrap();

            let mut expected_first_comments = Slice::<Comment>::nil();
            if !expected.is_empty() {
                let variable = format!("testFullFirstComments{expected}");
                expected_first_comments = dbcs_var(&format!("test{n}"), &variable);
            }
            assert_eq!(got.first_comments, expected_first_comments);
            assert_eq!(got.first_comments_md5, expected_md5);
            let mut expected_the_rest = Bytes::nil();
            if n == 6 || n >= 11 {
                expected_the_rest = bytes("TheRestCommentsDBCS", n);
            }
            assert_eq!(to_bytes(got.the_rest_comments_dbcs), expected_the_rest);

            update_comments(&got.first_comments, seconds(update_time))
                .await
                .unwrap();
        });
    }
}

#[test]
fn test_split_first_comments() {
    let t = go_test!("Test_splitFirstComments");
    for n in 0..=15 {
        t.run(&case_name(n), || {
            let comments_dbcs = bytes("Comment", n);
            let (first_comments, the_rest) = split_first_comments(&comments_dbcs);
            assert_eq!(to_bytes(first_comments), bytes("FirstCommentsDBCS", n));
            assert_eq!(to_bytes(the_rest), bytes("TheRestCommentsDBCS", n));
        });
    }
}
