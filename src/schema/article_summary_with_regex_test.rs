use super::article_summary_test::general_articles;
use super::article_test::bottom_article;
use super::testinit::setup_test;
use super::*;
use crate::boardd::Post;
use crate::go_test;
use crate::gocompat::Slice;
use crate::pttbbs::ptttype::{SUBJECT_FORWARD, SUBJECT_REPLY};
use crate::testutil::fixture;
use crate::types::{NanoTS, now_nano_ts};

const REGEX_ABCD: &[&str] = &["a", "b", "c", "d", "ab", "bc", "cd", "abc", "bcd", "abcd"];

#[test]
fn test_article_title_to_title_regex_core() {
    let t = go_test!("Test_articleTitleToTitleRegexCore");
    let regex_chinese = [
        "再",
        "來",
        "呢",
        "？",
        "～",
        "再來",
        "來呢",
        "呢？",
        "？～",
        "再來呢",
        "來呢？",
        "呢？～",
        "再來呢？",
        "來呢？～",
        "再來呢？～",
    ];
    let cases = [
        ("abcd with 3", "abcd", 3, &REGEX_ABCD[..9]),
        ("abcd with 4", "abcd", 4, REGEX_ABCD),
        ("abcd with 5", "abcd", 5, REGEX_ABCD),
        ("再來呢？～ with 5", "再來呢？～", 5, &regex_chinese),
    ];
    for (name, title, n_gram, expected) in cases {
        t.run(name, || {
            let title: Vec<char> = title.chars().collect();
            let got = article_title_to_title_regex_core(&title, n_gram);
            assert_eq!(got, expected);
        });
    }
}

#[test]
fn test_article_title_to_title_regex() {
    let t = go_test!("Test_articleTitleToTitleRegex");
    let regex_abcde: &[&str] = &[
        "a", "b", "c", "d", "e", "ab", "bc", "cd", "de", "abc", "bcd", "cde", "abcd", "bcde",
        "abcde",
    ];
    let regex_abcdef: &[&str] = &[
        "a", "b", "c", "d", "e", "f", "ab", "bc", "cd", "de", "ef", "abc", "bcd", "cde", "def",
        "abcd", "bcde", "cdef", "abcde", "bcdef",
    ];
    let cases = [
        ("title only with abcd", "abcd", REGEX_ABCD),
        ("title only with abcde", "abcde", regex_abcde),
        ("title only with abcdef", "abcdef", regex_abcdef),
        ("title with class", "abcdef", regex_abcdef),
    ];
    for (name, title, expected) in cases {
        t.run(name, || {
            assert_eq!(article_title_to_title_regex(title).into_vec(), expected);
        });
    }
}

#[test]
fn test_update_article_summary_with_regexes() {
    let t = go_test!("TestUpdateArticleSummaryWithRegexes");
    let _state = setup_test();

    let update_nano_ts0 = now_nano_ts() - NanoTS(200);
    for update_nano_ts in [update_nano_ts0, now_nano_ts()] {
        t.run_async("", async {
            let articles = general_articles();
            let articles: Vec<ArticleSummaryWithRegex> = articles
                .iter()
                .map(|each| ArticleSummaryWithRegex::new(each, update_nano_ts, false))
                .collect();
            let result = update_article_summary_with_regexes(&articles, update_nano_ts).await;
            assert_eq!(result, Ok(()));
            let expected: Slice<ArticleSummaryWithRegex> =
                fixture::schema_var("generalWithRegexes");
            assert_eq!(expected.len(), articles.len());
            for expected in expected {
                let expected = ArticleSummaryWithRegex {
                    update_nano_ts,
                    ..expected
                };
                let (board, article) = (&expected.bboard_id, &expected.article_id);
                let got = get_article_summary_with_regex(board, article).await;
                assert_eq!(got, Ok(Some(expected)));
            }
        });
    }
}

#[test]
fn test_parse_title() {
    let t = go_test!("Test_parseTitle");
    let cases = [
        ("[CPBL] 這裡是棒球板", "CPBL", "這裡是棒球板"),
        ("[八卦] 這裡是八卦板", "八卦", "這裡是八卦板"),
        ("[a一d]abcd", "a一d", "abcd"),
        ("[ad一]abcd", "ad一", "abcd"),
        ("[ad  ]abcd", "ad", "abcd"),
        ("[NBA ]這裡是 NBA 板", "NBA", "這裡是 NBA 板"),
        ("[0123]這裡是 NBA 板", "0123", "這裡是 NBA 板"),
        ("[0123 ]這裡是 NBA 板", "", "[0123 ]這裡是 NBA 板"),
        ("[NBA  ]這裡是 NBA 板", "", "[NBA  ]這裡是 NBA 板"),
        ("[NBA 這裡是 NBA 板", "", "[NBA 這裡是 NBA 板"),
    ];
    for (full_title, the_class, title) in cases {
        t.run("", || {
            assert_eq!(parse_title(full_title), (the_class, title))
        });
    }
}

#[test]
fn test_parse_subject_ex() {
    let t = go_test!("Test_parseSubjectEx");
    let cases = [
        ("Re: Fw: [轉錄] [NBA ] 這裡是 NBA 板", SUBJECT_REPLY),
        ("Fw: [轉錄] Re: [NBA ] 這裡是 NBA 板", SUBJECT_FORWARD),
        ("[轉錄] Re:Re:Re: [NBA ] 這裡是 NBA 板", SUBJECT_FORWARD),
    ];
    for (full_title, subject_type) in cases {
        t.run("", || {
            let expected = (subject_type, "[NBA ] 這裡是 NBA 板");
            assert_eq!(parse_subject_ex(full_title), expected);
        });
    }
}

#[test]
fn test_new_article_summary_with_regex_from_pb_article() {
    let t = go_test!("TestNewArticleSummaryWithRegexFromPBArticle");
    let post = Post {
        filename: "M.1608388506.A.85D".into(),
        title: "Re:Re:Re: Fw:[轉錄] [爆卦]這裡是八卦板".into(),
        modified_nsec: 1608388508000000000,
        num_ratings: 12,
        owner: "SYSOP".into(),
        ..Default::default()
    };
    t.run("", || {
        let got = new_article_summary_with_regex_from_pb_article(
            &"board0".into(),
            &post,
            NanoTS(1734567890000000000),
            false,
        );
        let expected = ArticleSummaryWithRegex {
            is_bottom: false,
            ..bottom_article()
        };
        assert_eq!(got, Some(expected));
    });
}

#[test]
fn a_subject_of_one_or_two_bytes_panics() {
    for title in [
        "a",
        "ab",
        " ab ",
        "é",
        "Re:a",
        "Re: ab",
        "Fw:Re: a",
        "[轉錄]é",
    ] {
        let parsed = std::panic::catch_unwind(|| parse_subject_ex(title));
        assert!(parsed.is_err(), "{title:?}");
    }
    assert_eq!(parse_subject_ex("Re: abc"), (SUBJECT_REPLY, "abc"));
}
