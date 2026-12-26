use super::dates::{format, parse};

/// Exported with `http.ParseTime` in Go 1.26.
#[test]
fn dates_are_parsed_like_go() {
    const TIME: i64 = 1767323045;
    for (text, expected) in [
        ("Fri, 02 Jan 2026 03:04:05 GMT", Some(TIME)),
        ("fri, 02 JAN 2026 03:04:05 GMT", Some(TIME)),
        ("Mon, 02 Jan 2026 03:04:05 GMT", Some(TIME)),
        ("Fri, 02 Jan 2026 3:04:05 GMT", Some(TIME)),
        ("Fri, 02 Jan 2026 03:04:05.9 GMT", Some(TIME)),
        ("Fri,  02  Jan 2026 03:04:05 GMT", Some(TIME)),
        ("Fri, 2 Jan 2026 03:04:05 GMT", None),
        ("Fri, 02 Jan 2026 03:04:05 gmt", None),
        ("Fri, 02 Jan 2026 03:04:05 UTC", None),
        ("Fri, 02 Jan 2026 03:04:05", None),
        ("Fri, 02 Jan 2026 03:04:05 GMT ", None),
        ("Fri, 32 Jan 2026 03:04:05 GMT", None),
        ("Fri, 30 Feb 2026 03:04:05 GMT", None),
        ("Fri, 29 Feb 2024 03:04:05 GMT", Some(1709175845)),
        ("Fri, 02 Jan 2026 24:04:05 GMT", None),
        ("Fri, 02 Jan 2026 03:60:05 GMT", None),
        ("Fri, 02 Jan 2026 03:04:60 GMT", None),
        ("Fri, 02 Jan 2026 3:4:05 GMT", None),
        ("Fri, 02 Jan 26 03:04:05 GMT", None),
        ("Fri, 00 Jan 2026 03:04:05 GMT", None),
        ("Fri, 02 January 2026 03:04:05 GMT", None),
        ("Friday, 02-Jan-26 03:04:05 GMT", Some(TIME)),
        ("Friday, 02-Jan-69 03:04:05 GMT", Some(-31438555)),
        ("Friday, 02-Jan-68 03:04:05 GMT", Some(3092699045)),
        ("Fri, 02-Jan-26 03:04:05 GMT", None),
        ("Friday, 02-Jan-2026 03:04:05 GMT", None),
        ("Friday, 02-Jan-26 03:04:05 UTC", Some(TIME)),
        ("Friday, 2-Jan-26 03:04:05 GMT", None),
        ("Fri Jan  2 03:04:05 2026", Some(TIME)),
        ("Fri Jan 2 03:04:05 2026", Some(TIME)),
        ("Fri Jan 02 03:04:05 2026", Some(TIME)),
        ("Fri Jan 12 03:04:05 2026", Some(1768187045)),
        ("Fri Jan  2 03:04:05 26", None),
        ("FriJan 2 03:04:05 2026", None),
        ("Thu, 01 Jan 1970 00:00:00 GMT", Some(0)),
        ("Mon, 29 Feb 1960 01:02:03 GMT", Some(-310517877)),
        ("", None),
        ("x", None),
    ] {
        assert_eq!(parse(text), expected, "{text}");
    }
}

#[test]
fn a_date_is_in_gmt() {
    assert_eq!(format(1767323045).unwrap(), "Fri, 02 Jan 2026 03:04:05 GMT");
}
