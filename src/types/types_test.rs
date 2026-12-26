use chrono::NaiveDate;

use super::*;
use crate::go_test;
use crate::gocompat::Time;
use crate::pttbbs::types::Time4;
use crate::testutil::serial;

const NANO_TS: NanoTS = NanoTS(1_234_567_890_000_000_000);

/// `time.Date(2009, time.Month(2), 14, 7, 31, 30, 0, TIMEZONE)`.
fn valentine() -> Time {
    let date = NaiveDate::from_ymd_opt(2009, 2, 14).unwrap();
    Time::from_local(date.and_hms_opt(7, 31, 30).unwrap(), TIMEZONE.get())
}

#[test]
fn test_nano_ts_base64() {
    let t = go_test!("TestNanoTS_Base64");

    let tests = [
        (0, "AAAAAAAAAAA"),
        (1234567890000000000, "ESIQ9HaNtAA"),
        (1234567891000000000, "ESIQ9LIofgA"),
        (1623481669497326980, "FofD-hG_DYQ"),
        (1623481493520955346, "FofD0Ri8t9I"),
        (9223372036854775807, "f_________8"),
        (-9223372036854775808, "gAAAAAAAAAA"),
        (-1, "__________8"),
        (1037679702000000000, "DmaUMOxX3AA"),
        (1271476830000000000, "EaUxcLhKLAA"),
        (1303012830000000000, "EhU7Q-XtLAA"),
        (1608375447000000000, "FlIY8o_lJgA"),
        (1607624123000000000, "Fk9tn0_DjgA"),
        (1583512020002100000, "FfnDytnJUyA"),
    ];
    for (nano_ts, expected) in tests {
        t.run("", || assert_eq!(NanoTS(nano_ts).base64(), expected));
    }
}

#[test]
fn test_to_comment_id() {
    let t = go_test!("TestToCommentID");

    let tests = [
        (0, "AAAAAAAAAAA:testMD5"),
        (1234567890000000000, "ESIQ9HaNtAA:testMD5"),
        (9223372036854775807, "f_________8:testMD5"),
        (-9223372036854775808, "gAAAAAAAAAA:testMD5"),
        (-1, "__________8:testMD5"),
    ];
    for (nano_ts, expected) in tests {
        t.run("", || {
            assert_eq!(to_comment_id(NanoTS(nano_ts), "testMD5"), expected);
        });
    }
}

#[test]
fn test_to_reply_id() {
    let t = go_test!("TestToReplyID");

    t.run("", || {
        assert_eq!(
            to_reply_id(&"gAAAAAAAAAA:testMD5".into()),
            CommentID::from("gAAAAAAAAAA:testMD5:R")
        );
    });
}

#[test]
fn test_time4_to_nano_ts() {
    let t = go_test!("TestTime4ToNanoTS");

    t.run("", || {
        assert_eq!(time4_to_nano_ts(Time4(1234567890)), NANO_TS);
    });
}

#[test]
fn test_time8_to_nano_ts() {
    let t = go_test!("TestTime8_ToNanoTS");

    t.run("", || assert_eq!(Time8(1234567890).to_nano_ts(), NANO_TS));
}

#[test]
fn test_nano_ts_to_time8() {
    let t = go_test!("TestNanoTS_ToTime8");

    t.run("", || assert_eq!(NANO_TS.to_time8(), Time8(1234567890)));
}

#[test]
fn test_nano_ts_to_time4() {
    let t = go_test!("TestNanoTS_ToTime4");

    t.run("", || assert_eq!(NANO_TS.to_time4(), Time4(1234567890)));
}

#[test]
fn test_nano_ts_to_time() {
    let t = go_test!("TestNanoTS_ToTime");
    let _serial = serial();

    t.run("", || {
        let got = NANO_TS.to_time();
        assert_eq!(got, valentine());
        assert_eq!(got.format_rfc3339(), "2009-02-14T07:31:30+08:00");
    });
}

#[test]
fn test_nano_ts_to_nano_ts_by_min() {
    let t = go_test!("TestNanoTS_ToNanoTSByMin");

    let minute = NanoTS(1234567860000000000);
    for nano_ts in [NANO_TS, minute] {
        t.run("", || assert_eq!(nano_ts.to_nano_ts_by_min(), minute));
    }
}

#[test]
fn test_base64_to_nano_ts() {
    let t = go_test!("TestBase64ToNanoTS");

    let tests = [
        ("AAAAAAAAAAA", 0),
        ("ESIQ9HaNtAA", 1234567890000000000),
        ("f_________8", 9223372036854775807),
        ("gAAAAAAAAAA", -9223372036854775808),
        ("__________8", -1),
        ("DmaUMLDbloA", 1037679701002000000),
    ];
    for (b64, expected) in tests {
        t.run("", || {
            assert_eq!(base64_to_nano_ts(b64).unwrap(), NanoTS(expected));
        });
    }
}

#[test]
fn test_time_to_nano_ts() {
    let t = go_test!("TestTimeToNanoTS");
    let _serial = serial();

    t.run("", || assert_eq!(time_to_nano_ts(valentine()), NANO_TS));
}

#[test]
fn test_date_str_to_time() {
    let t = go_test!("TestDateStrToTime");
    let _serial = serial();

    t.run("", || {
        let got = date_str_to_time("2009/02/14").unwrap();
        assert_eq!(time_to_nano_ts(got), NanoTS(1234540800000000000));
    });
}

#[test]
fn test_date_year_time_str_to_time() {
    let t = go_test!("TestDateYearTimeStrToTime");
    let _serial = serial();

    t.run("", || {
        let got = date_year_time_str_to_time("02/14/2009 07:31:30").unwrap();
        assert_eq!(got, valentine());
    });
}

#[test]
fn test_date_min_str_to_time() {
    let t = go_test!("TestDateMinStrToTime");
    let _serial = serial();

    t.run("", || {
        let got = date_min_str_to_time("2009/02/14 07:31").unwrap();
        assert_eq!(time_to_nano_ts(got), NanoTS(1234567860000000000));
    });
}

#[test]
fn test_new_date_time() {
    let t = go_test!("TestNewDateTime");
    let _serial = serial();

    t.run("", || {
        let got = new_date_time(2009, 2, 14, 7, 31, 30);
        assert_eq!(time_to_nano_ts(got), NANO_TS);
    });
}

#[test]
fn test_man_article_id_to_create_time() {
    let t = go_test!("TestManArticleID_ToCreateTime");

    t.run("", || {
        assert_eq!(
            ManArticleID::from("M.1234567890.A.ABC").to_create_time(),
            NANO_TS
        );
    });
}
