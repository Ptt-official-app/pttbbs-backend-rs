use super::url::GoUrl;

/// Exported with `http.NewRequest`, `URL.RequestURI` and the error of `http.Client.Do` in Go 1.26.
const GO_URLS: &[(&str, &str, &str)] = &[
    (
        "http://h:1/v1/board/10_WhoAmI/article/1VrooM21?",
        "/v1/board/10_WhoAmI/article/1VrooM21?",
        "http://h:1/v1/board/10_WhoAmI/article/1VrooM21?",
    ),
    ("http://h:1", "/", "http://h:1"),
    ("http://h:1?a=b", "/?a=b", "http://h:1?a=b"),
    ("http://h:1/a b", "/a%20b", "http://h:1/a%20b"),
    (
        "http://h:1/測試",
        "/%E6%B8%AC%E8%A9%A6",
        "http://h:1/%E6%B8%AC%E8%A9%A6",
    ),
    (
        "http://h:1/a%2fb/%E6%B8%AC",
        "/a%2fb/%E6%B8%AC",
        "http://h:1/a%2fb/%E6%B8%AC",
    ),
    ("http://h:1/a%2fb c", "/a/b%20c", "http://h:1/a/b%20c"),
    (
        "http://h:1/a!b'(c)*[d]",
        "/a!b'(c)*[d]",
        "http://h:1/a!b'(c)*[d]",
    ),
    (
        "http://h:1/a!b'(c)*[d] {e}|\\^`\"<>",
        "/a%21b%27%28c%29%2A%5Bd%5D%20%7Be%7D%7C%5C%5E%60%22%3C%3E",
        "http://h:1/a%21b%27%28c%29%2A%5Bd%5D%20%7Be%7D%7C%5C%5E%60%22%3C%3E",
    ),
    ("http://h:1/a?b?c=d", "/a?b?c=d", "http://h:1/a?b?c=d"),
    ("http://h:1/a??", "/a??", "http://h:1/a??"),
    ("http://h:1/a#frag?max=1", "/a", "http://h:1/a#frag?max=1"),
    ("http://h:1/a#frag ment", "/a", "http://h:1/a#frag%20ment"),
    (
        "http://user:secret@h:1/a;b=c,d&e+f~$",
        "/a;b=c,d&e+f~$",
        "http://user:***@h:1/a;b=c,d&e+f~$",
    ),
];

const GO_ERRORS: &[(&str, &str)] = &[
    (
        "http://h:1/a%zz?x=1",
        r#"parse "http://h:1/a%zz?x=1": invalid URL escape "%zz""#,
    ),
    (
        "http://h:1/a%",
        r#"parse "http://h:1/a%": invalid URL escape "%""#,
    ),
    (
        "http://h:1/a\nb",
        r#"parse "http://h:1/a\nb": net/url: invalid control character in URL"#,
    ),
    (
        "http://h:1/a#%zz",
        r#"parse "http://h:1/a#%zz": invalid URL escape "%zz""#,
    ),
];

#[test]
fn urls_are_sent_and_shown_like_go() {
    for (url, target, display) in GO_URLS {
        let parsed = GoUrl::parse(url).unwrap();
        assert_eq!(parsed.display(), *display);
        let sent = parsed.to_reqwest().unwrap();
        let query = sent.query().map(|query| format!("?{query}"));
        assert_eq!(
            format!("{}{}", sent.path(), query.unwrap_or_default()),
            *target
        );
    }
}

#[test]
fn urls_that_go_refuses_have_the_same_error() {
    for (url, error) in GO_ERRORS {
        assert_eq!(GoUrl::parse(url).unwrap_err().to_string(), *error);
    }
}

#[test]
fn urls_that_reqwest_changes_are_refused() {
    for path in [
        "/a/../b",
        "/a/%2e%2e/b",
        "/a/%2E./b",
        "/a/./b",
        "/..",
        "/a?b='c'",
        "/a?b c",
    ] {
        let url = GoUrl::parse(&format!("http://h:1{path}")).unwrap();
        let error = url.to_reqwest().unwrap_err();
        assert_eq!(
            error.to_string(),
            "unsupported path or query in URL",
            "{path}"
        );
    }
}
