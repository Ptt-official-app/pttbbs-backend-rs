use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

use super::email::address;
use super::*;
use crate::go_test;
use crate::testutil::{block_on, serial, spawn};
use crate::types::{BBSNAME, EMAIL_FROM, EMAIL_SERVER, SENDER_SUFFIX};

#[test]
fn test_encode_rfc2047() {
    let t = go_test!("Test_encodeRFC2047");
    for (text, want) in [("測試", "=?utf-8?b?5ris6Kmm?="), ("test", "test")] {
        t.run("", || assert_eq!(encode_rfc2047(text), want));
    }
}

/// Exported with `mime.BEncoding.Encode` of Go 1.26.
#[test]
fn long_texts_are_split_into_words_like_go() {
    let tests = [
        ("", ""),
        ("a\tb", "a\tb"),
        ("new\nline", "=?utf-8?b?bmV3CmxpbmU=?="),
        ("\u{1f600} x", "=?utf-8?b?8J+YgCB4?="),
        (
            &"測試".repeat(20),
            "=?utf-8?b?5ris6Kmm5ris6Kmm5ris6Kmm5ris6Kmm5ris6Kmm5ris6Kmm5ris6Kmm5ris?= =?utf-8?b?6Kmm5ris6Kmm5ris6Kmm5ris6Kmm5ris6Kmm5ris6Kmm5ris6Kmm5ris6Kmm?= =?utf-8?b?5ris6Kmm5ris6Kmm5ris6Kmm5ris6Kmm5ris6Kmm?=",
        ),
        (
            &"a測".repeat(30),
            "=?utf-8?b?Yea4rGHmuKxh5risYea4rGHmuKxh5risYea4rGHmuKxh5risYea4rGHmuKxh?= =?utf-8?b?5risYea4rGHmuKxh5risYea4rGHmuKxh5risYea4rGHmuKxh5risYea4rGE=?= =?utf-8?b?5risYea4rGHmuKxh5risYea4rGHmuKxh5risYea4rA==?=",
        ),
    ];
    for (text, want) in tests {
        assert_eq!(encode_rfc2047(text), want);
    }
}

/// Exported with `mail.Address.String` of Go 1.26.
#[test]
fn addresses_are_written_like_go() {
    let addresses = [
        ("a@b.c", "<a@b.c>"),
        ("a.b@c", "<a.b@c>"),
        (".a@c", r#"<".a"@c>"#),
        ("a.@c", r#"<"a."@c>"#),
        ("a..b@c", r#"<"a..b"@c>"#),
        ("a b@c", r#"<"a b"@c>"#),
        (r#"a"b\@c"#, r#"<"a\"b\\"@c>"#),
        ("noat", "<noat@>"),
        ("", "<@>"),
        ("測@c", "<測@c>"),
        ("a@b@c", r#"<"a@b"@c>"#),
        ("a\u{1}b@c", r#"<"ab"@c>"#),
        ("a>b@c.d", r#"<"a>b"@c.d>"#),
    ];
    for (raw, want) in addresses {
        assert_eq!(address("", raw), want);
    }

    let names = [
        ("test", r#""test""#),
        ("a\tb", "\"a\tb\""),
        (r#"a"b"#, r#""a\"b""#),
        ("測試", "=?utf-8?q?=E6=B8=AC=E8=A9=A6?="),
        ("é=_? x", "=?utf-8?q?=C3=A9=3D=5F=3F_x?="),
        ("new\nline", "=?utf-8?q?new=0Aline?="),
        (
            "新批踢踢管理員",
            "=?utf-8?q?=E6=96=B0=E6=89=B9=E8=B8=A2=E8=B8=A2=E7=AE=A1=E7=90=86=E5=93=A1?=",
        ),
        (
            &"a測".repeat(30),
            "=?utf-8?q?a=E6=B8=ACa=E6=B8=ACa=E6=B8=ACa=E6=B8=ACa=E6=B8=ACa=E6=B8=ACa?= =?utf-8?q?=E6=B8=ACa=E6=B8=ACa=E6=B8=ACa=E6=B8=ACa=E6=B8=ACa=E6=B8=ACa?= =?utf-8?q?=E6=B8=ACa=E6=B8=ACa=E6=B8=ACa=E6=B8=ACa=E6=B8=ACa=E6=B8=ACa?= =?utf-8?q?=E6=B8=ACa=E6=B8=ACa=E6=B8=ACa=E6=B8=ACa=E6=B8=ACa=E6=B8=ACa?= =?utf-8?q?=E6=B8=ACa=E6=B8=ACa=E6=B8=ACa=E6=B8=ACa=E6=B8=ACa=E6=B8=AC?=",
        ),
    ];
    for (name, want) in names {
        assert_eq!(address(name, "a@b.c"), format!("{want} <a@b.c>"));
    }
}

/// Points `EMAIL_SERVER` at a server that returns what it has received.
fn start_smtp_server(ehlo: &'static str, rcpt: &'static str) -> JoinHandle<String> {
    BBSNAME.set("測".into());
    SENDER_SUFFIX.set("試".into());
    EMAIL_FROM.set("from@x".into());
    let listener = block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
    EMAIL_SERVER.set(listener.local_addr().unwrap().to_string());
    let session = async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut stream = BufReader::new(stream);
        stream.write_all(b"220 fake\r\n").await.unwrap();
        let mut received = String::new();
        let mut in_data = false;
        loop {
            let line_start = received.len();
            if stream.read_line(&mut received).await.unwrap() == 0 {
                return received;
            }
            let answer = match &received[line_start..] {
                ".\r\n" => {
                    in_data = false;
                    "250 queued\r\n"
                }
                _ if in_data => continue,
                "DATA\r\n" => {
                    in_data = true;
                    "354 go\r\n"
                }
                "QUIT\r\n" => "221 bye\r\n",
                line if line.starts_with("EHLO") => ehlo,
                line if line.starts_with("RCPT") => rcpt,
                _ => "250 ok\r\n",
            };
            stream.write_all(answer.as_bytes()).await.unwrap();
        }
    };
    spawn(session)
}

fn reset_config() {
    BBSNAME.reset();
    SENDER_SUFFIX.reset();
    EMAIL_FROM.reset();
    EMAIL_SERVER.reset();
}

const MESSAGE: &str = "DATA\r\n\
    From: =?utf-8?q?=E6=B8=AC=E8=A9=A6?= <from@x>\r\n\
    To: <to@y>\r\n\
    Subject: =?utf-8?b?5ris6Kmm?=\r\n\
    MIME-Version: 1.0\r\n\
    Content-Type: text/html; charset=\"utf-8\"\r\n\
    Content-Transfer-Encoding: base64\r\n\
    \r\n\
    YWJj\r\n\
    .\r\n\
    QUIT\r\n";

/// The commands are those of Go's `smtp.SendMail`.
#[test]
fn an_email_is_sent_like_go() {
    let _serial = serial();
    let tests = [
        ("250 fake\r\n", ""),
        (
            "250-fake\r\n250-8BITMIME\r\n250 SMTPUTF8\r\n",
            " BODY=8BITMIME SMTPUTF8",
        ),
    ];
    for (ehlo, options) in tests {
        let server = start_smtp_server(ehlo, "250 ok\r\n");
        let got = block_on(send_email(&["to@y"], "測試", "abc"));
        assert_eq!(got, Ok(()));
        let commands =
            format!("EHLO localhost\r\nMAIL FROM:<from@x>{options}\r\nRCPT TO:<to@y>\r\n");
        assert_eq!(block_on(server).unwrap(), commands + MESSAGE);
    }
    reset_config();
}

#[test]
fn a_refused_recipient_is_an_error() {
    let _serial = serial();
    let server = start_smtp_server("250 fake\r\n", "550 no such user\r\n");
    let got = block_on(send_email(&["to@y"], "test", "abc"));
    assert_eq!(got.unwrap_err().to_string(), r#"550 "no such user""#);
    assert!(!block_on(server).unwrap().contains("DATA"));
    reset_config();
}

#[test]
fn line_breaks_in_an_address_are_refused_before_connecting() {
    let _serial = serial();
    EMAIL_SERVER.set("127.0.0.1:1".into());
    let got = block_on(send_email(&["to@y>\r\nRCPT TO:<other@z"], "test", "abc"));
    let error = got.unwrap_err().to_string();
    assert_eq!(error, "smtp: A line must not contain CR or LF");
    let got = block_on(send_email(&["to@y"], "test", "abc"));
    assert_eq!(
        got.unwrap_err().to_string(),
        "dial tcp 127.0.0.1:1: connect: connection refused"
    );
    reset_config();
}

#[test]
fn no_email_is_sent_while_the_backend_is_replaced() {
    let _serial = serial();
    EMAIL_SERVER.set("127.0.0.1:1".into());
    let _backend = testinit::set_is_test();
    assert_eq!(block_on(send_email(&["to@y"], "test", "abc")), Ok(()));
    reset_config();
}
