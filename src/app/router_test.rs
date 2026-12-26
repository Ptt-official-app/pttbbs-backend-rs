//! What the recorded answers of Go do not show, over real connections.

use std::os::unix::fs::symlink;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::Duration;

use axum::body::Bytes;
use mongodb::bson::{Document, doc};
use prometheus::TextEncoder;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::sync::Notify;
use tokio::time::timeout;

use super::init_router;
use super::router::{init_gin, new_gin_engine};
use super::testinit::{AccessLog, Server, answer, list, log_in, request, set_up_service};
use crate::metrics::{METRICS, ROUTE_NO_ROUTE};
use crate::testutil::http_server::{Answer, HttpServer};
use crate::testutil::raw_http::{Message, read_message};
use crate::testutil::{block_on, mongo_database, serial, wait_until};
use crate::types::{
    AUTH_RATE_LIMIT_PER_IP, OIDC_OP_SIGNING_KEY_FILE, STATIC_DIR, TRUSTED_PROXIES, ZK_PREFIX,
};

async fn connect(server: &Server, request: &[u8]) -> BufReader<TcpStream> {
    let mut stream = BufReader::new(TcpStream::connect(&server.address).await.unwrap());
    stream.write_all(request).await.unwrap();
    stream
}

async fn send(server: &Server, request: &[u8]) -> Message {
    let mut stream = connect(server, request).await;
    read_message(&mut stream, Some("GET")).await.unwrap()
}

fn get(target: &str) -> Vec<u8> {
    format!("GET {target} HTTP/1.1\r\nHost: example.com\r\n\r\n").into_bytes()
}

fn status(message: &Message) -> &str {
    message.start.split(' ').nth(1).unwrap()
}

fn requests_total(route: &str, code: &str) -> f64 {
    let text = TextEncoder::new().encode_to_string(&METRICS.registry.gather());
    let name = format!(
        r#"pttbbs_backend_http_requests_total{{code="{code}",method="GET",route="{route}"}} "#
    );
    let text = text.unwrap();
    let count = text.lines().find_map(|line| line.strip_prefix(&name));
    count.map_or(0.0, |count| count.parse().unwrap())
}

#[test]
fn a_handler_runs_to_its_end_without_its_client() {
    let _serial = serial();
    let begun = Arc::new(Notify::new());
    let gone = Arc::new(Notify::new());
    let is_done = Arc::new(AtomicBool::new(false));
    let log = AccessLog::default();
    let mut engine = new_gin_engine().unwrap();
    engine.log_to(log.output());
    engine.get("/slow", {
        let (begun, gone, is_done) = (begun.clone(), gone.clone(), is_done.clone());
        async move || {
            begun.notify_one();
            gone.notified().await;
            // The server has time to see that the client is gone.
            tokio::time::sleep(Duration::from_millis(100)).await;
            is_done.store(true, SeqCst);
            "done"
        }
    });
    let before = requests_total("/slow", "200");
    let server = Server::start(engine);
    block_on(async {
        let stream = connect(&server, &get("/slow")).await;
        begun.notified().await;
        drop(stream);
        gone.notify_one();
        wait_until(async || is_done.load(SeqCst)).await;
        wait_until(async || requests_total("/slow", "200") == before + 1.0).await;
    });
    assert!(log.take().contains("| GET      \"/slow\""));
}

#[test]
fn a_panic_is_a_500_and_the_connection_goes_on() {
    let _serial = serial();
    let log = AccessLog::default();
    let mut engine = new_gin_engine().unwrap();
    engine.log_to(log.output());
    engine.get("/panic", async || {
        tokio::task::yield_now().await;
        if true {
            panic!("on purpose");
        }
    });
    engine.no_route(async || "no route");
    let before = (
        requests_total("/panic", "500"),
        requests_total(ROUTE_NO_ROUTE, "200"),
    );
    let server = Server::start(engine);
    block_on(async {
        let mut stream = connect(&server, &get("/panic")).await;
        let answer = read_message(&mut stream, Some("GET")).await.unwrap();
        assert_eq!(status(&answer), "500");
        assert!(answer.body.is_empty());
        assert_eq!(answer.header("x-content-type-options"), "nosniff");
        assert_eq!(answer.header("x-frame-options"), "SAMEORIGIN");

        stream.write_all(&get("/other")).await.unwrap();
        let answer = read_message(&mut stream, Some("GET")).await.unwrap();
        assert_eq!(
            (status(&answer), &answer.body[..]),
            ("200", &b"no route"[..])
        );
    });
    let after = (
        requests_total("/panic", "500"),
        requests_total(ROUTE_NO_ROUTE, "200"),
    );
    assert_eq!(after, (before.0 + 1.0, before.1 + 1.0));
    let log = log.take();
    let lines: Vec<&str> = log.lines().collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].contains("| 500 |") && lines[0].ends_with("| GET      \"/panic\""));
    assert!(lines[1].contains("| 200 |") && lines[1].ends_with("| GET      \"/other\""));
}

/// The address decides about the limit of logins, and who may register a client.
#[test]
fn a_client_cannot_make_up_its_address() {
    let _service = set_up_service();
    TRUSTED_PROXIES.set(list(&["127.0.0.1", "::1"]));
    AUTH_RATE_LIMIT_PER_IP.set(2);
    let engine = Arc::new(init_gin().unwrap());
    let authorization = format!("Bearer {}", block_on(log_in()));
    let post = async |peer: &str, path: &str, forwarded: &str| {
        let headers = [
            ("Host", "example.com"),
            ("Content-Type", "application/json"),
            ("X-Forwarded-For", forwarded),
            ("X-Real-IP", forwarded),
            ("Authorization", &authorization),
        ];
        let mut request = request("POST", path, &headers);
        *request.body_mut() = r#"{"client_id":"a","client_type":"app"}"#.into();
        answer(&engine, peer, request).await.status
    };
    block_on(async {
        let register = "/api/client/register";
        let mut statuses = Vec::new();
        for (peer, forwarded) in [
            ("203.0.113.7:1234", "127.0.0.1"),
            ("127.0.0.1:1234", "127.0.0.1, 203.0.113.7"),
            ("127.0.0.1:1234", "127.0.0.1"),
        ] {
            statuses.push(post(peer, register, forwarded).await);
        }
        assert_eq!(statuses, [401, 401, 200]);

        let mut statuses = Vec::new();
        for forwarded in ["198.51.100.1", "198.51.100.2", "198.51.100.3"] {
            statuses.push(post("203.0.113.7:1234", "/api/account/login", forwarded).await);
        }
        for made_up in ["198.51.100.1", "198.51.100.2", "198.51.100.3"] {
            let forwarded = format!("{made_up}, 203.0.113.8");
            statuses.push(post("127.0.0.1:1234", "/api/v1/account/login", &forwarded).await);
        }
        assert_eq!(statuses, [401, 401, 429, 401, 401, 429]);
    });
}

#[test]
fn a_large_body_is_read() {
    let _service = set_up_service();
    let server = Server::start(init_gin().unwrap());
    let input = "x".repeat(5 << 20);
    let body = format!(r#"{{"client_id":"{input}","input":""}}"#);
    let head =
        "POST /api/account/login HTTP/1.1\r\nHost: example.com\r\nContent-Type: application/json";
    let request = format!("{head}\r\nContent-Length: {}\r\n\r\n{body}", body.len());

    let answer = block_on(send(&server, request.as_bytes()));

    assert_eq!(status(&answer), "401");
}

#[test]
fn a_broken_body_ends_the_connection() {
    let _serial = serial();
    let mut engine = new_gin_engine().unwrap();
    engine.post("/read", async |body: Bytes| body);
    let server = Server::start(engine);
    let request =
        "POST /read HTTP/1.1\r\nHost: example.com\r\nTransfer-Encoding: chunked\r\n\r\nzz\r\n";
    block_on(async {
        let mut stream = connect(&server, request.as_bytes()).await;
        let answer = read_message(&mut stream, Some("POST")).await.unwrap();
        assert_eq!(status(&answer), "400");
        let end = timeout(Duration::from_secs(10), stream.fill_buf()).await;
        assert_eq!(end.unwrap().unwrap(), b"");
    });
}

/// Some systems drop an answer that the client has not read when they learn that the server has
/// closed the connection.
#[test]
fn a_connection_with_a_large_unread_body_closes_later_than_the_answer() {
    let _serial = serial();
    let mut engine = new_gin_engine().unwrap();
    engine.no_route(async || "no route");
    let server = Server::start(engine);
    let request = "POST / HTTP/1.1\r\nHost: example.com\r\nContent-Length: 1000000\r\n\r\nx";
    block_on(async {
        let mut stream = connect(&server, request.as_bytes()).await;
        let answer = timeout(
            Duration::from_secs(10),
            read_message(&mut stream, Some("POST")),
        );
        let answer = answer.await.unwrap().unwrap();
        assert_eq!(answer.header("connection"), "close");
        let early = timeout(Duration::from_millis(250), stream.fill_buf()).await;
        assert!(early.is_err());
        let end = timeout(Duration::from_secs(10), stream.fill_buf()).await;
        assert_eq!(end.unwrap().unwrap(), b"");
    });
}

/// Not the files next to and above the directory either, in any way that a client may name them.
#[test]
fn nothing_outside_the_static_directory_is_served() {
    const SECRET: &str = "only for the server";
    let _service = set_up_service();
    let root = std::env::temp_dir().join(format!("pttbbs-outside-{}", std::process::id()));
    let site = root.join("site");
    for directory in ["site/static/css", "site/assets", "site-other", "static"] {
        std::fs::create_dir_all(root.join(directory)).unwrap();
        std::fs::write(root.join(directory).join("secret.txt"), SECRET).unwrap();
    }
    std::fs::write(root.join("secret.txt"), SECRET).unwrap();
    std::fs::write(site.join("secret.txt"), SECRET).unwrap();
    for directory in ["static/css", "static", "assets"] {
        std::fs::write(site.join(directory).join("secret.txt"), "public").unwrap();
    }
    symlink("css", site.join("static/link")).unwrap();
    STATIC_DIR.set(site.to_str().unwrap().to_string());
    let server = Server::start(init_gin().unwrap());

    let ups = [
        "..",
        "%2e%2e",
        ".%2e",
        "%2E.",
        "..%00",
        "%252e%252e",
        "..;",
        "...",
        "%c0%ae%c0%ae",
        "link/..",
    ];
    let separators = ["/", "%2f", "\\", "%5c", "//", "/./"];
    let absolute = site.join("secret.txt").to_str().unwrap().to_string();
    let mut targets = vec![
        format!("/static{absolute}"),
        format!("/static/{absolute}"),
        format!("/static/%2f{absolute}"),
        format!("/static/file:{absolute}"),
        "/secret.txt".to_string(),
        "/static-other/secret.txt".to_string(),
    ];
    for prefix in [
        "/static",
        "/static/css",
        "/assets",
        "/static/nothing",
        "/favicon.ico",
    ] {
        for up in ups {
            for separator in separators {
                for depth in 1..=4 {
                    let path = format!("{separator}{up}").repeat(depth);
                    for file in ["", "secret.txt", "site-other/secret.txt", "site/secret.txt"] {
                        targets.push(format!("{prefix}{path}{separator}{file}"));
                    }
                }
            }
        }
    }
    let is_refused = |body: &[u8]| {
        let body = String::from_utf8_lossy(body);
        !body.contains(SECRET) && !body.contains("site-other")
    };
    block_on(async {
        let mut count = 0;
        let mut stream = connect(&server, b"").await;
        for target in &targets {
            stream.write_all(&get(target)).await.unwrap();
            let answer = read_message(&mut stream, Some("GET")).await.unwrap();
            assert!(is_refused(&answer.body), "{target}");
            count += usize::from(answer.body == b"public");
            if answer.header("connection") == "close" {
                stream = connect(&server, b"").await;
            }
        }
        // The paths that stay inside are served, so the others are not refused for another reason.
        assert!(count > 100, "{count}");
    });
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn only_the_proxies_of_the_link_routes_store_the_verification() {
    let _service = set_up_service();
    let verifier = HttpServer::start(|_| Answer::new(200, r#"{"verified":true}"#));
    ZK_PREFIX.set(verifier.url.clone());
    let server = Server::start(init_gin().unwrap());
    block_on(async {
        let token = log_in().await;
        let users = mongo_database().await.collection::<Document>("user");
        let is_verified = async || {
            let user = users.find_one(doc! {"user_id": "SYSOP"}).await.unwrap();
            user.unwrap()
                .get_bool("is_government_id")
                .unwrap_or_default()
        };
        for prefix in ["", "/api/v1/zk"] {
            for (path, want) in [("/challenge", false), ("/link-verify", true)] {
                let request = format!(
                    "POST {prefix}{path} HTTP/1.1\r\nHost: example.com\r\nAuthorization: Bearer {token}\r\nContent-Length: 2\r\n\r\n{{}}"
                );
                let answer = send(&server, request.as_bytes()).await;
                assert_eq!(status(&answer), "200", "{prefix}{path}");
                assert_eq!(is_verified().await, want, "{prefix}{path}");
            }
            let unset = doc! {"$unset": {"is_government_id": ""}};
            users.update_many(doc! {}, unset).await.unwrap();
        }
    });
    let received = verifier.received();
    let lengths: Vec<&str> = received
        .iter()
        .map(|r| r.header("Content-Length"))
        .collect();
    assert_eq!(lengths, ["2"; 4]);
}

#[test]
fn an_unusable_config_is_an_error() {
    let _service = set_up_service();
    assert!(init_router().is_ok());

    TRUSTED_PROXIES.set(list(&["127.0.0.1", "not-an-ip"]));
    assert!(init_router().is_err());
    TRUSTED_PROXIES.reset();

    OIDC_OP_SIGNING_KEY_FILE.set("/no/such/key.pem".into());
    let result = init_router();
    OIDC_OP_SIGNING_KEY_FILE.reset();
    assert!(result.is_err());
}

/// `docs/differences.md` describes these limits of the HTTP library.
#[test]
fn the_limits_of_requests_are_known() {
    let _serial = serial();
    let mut engine = new_gin_engine().unwrap();
    engine.no_route(async || "no route");
    let server = Server::start(engine);
    let with_headers = |count: usize| {
        let headers = "X: 1\r\n".repeat(count - 1);
        format!("GET / HTTP/1.1\r\nHost: example.com\r\n{headers}\r\n")
    };
    let with_header = |length: usize| {
        let value = "x".repeat(length);
        format!("GET / HTTP/1.1\r\nHost: example.com\r\nX: {value}\r\n\r\n")
    };
    let with =
        |line: &str, header: &str| format!("{line}\r\nHost: example.com\r\n{header}\r\n\r\n");
    let long = |length: usize| String::from_utf8(get(&"/".repeat(length))).unwrap();
    for (request, want) in [
        (with_headers(100), "200"),
        (with_headers(101), "431"),
        (with_header(400_000), "200"),
        (with_header(1_000_000), "431"),
        (long(65_534), "200"),
        (long(65_535), "414"),
        (
            "GET /中?文 HTTP/1.1\r\nHost: example.com\r\n\r\n".into(),
            "200",
        ),
        (
            "GET http://example.com HTTP/1.1\r\nHost: example.com\r\n\r\n".into(),
            "200",
        ),
        (format!("\r\n\n{}", with_headers(1)), "200"),
        (with("GET / HTTP/1.1", "Expect: x"), "200"),
        (with("GET / HTTP/1.1", "X: 1\r\n 2"), "400"),
        (with("GET / HTTP/1.2", "X: 1"), "400"),
        (
            with("POST / HTTP/1.0", "Transfer-Encoding: chunked") + "0\r\n\r\n",
            "400",
        ),
        (
            with("POST / HTTP/1.1", "Content-Length: 18446744073709551615"),
            "431",
        ),
        (
            with("POST / HTTP/1.1", "Content-Length: 9223372036854775808"),
            "200",
        ),
        (with("GET http:///x HTTP/1.1", "X: 1"), "400"),
        (with("GET http:/x HTTP/1.1", "X: 1"), "400"),
        (with("GET x:/x HTTP/1.1", "X: 1"), "400"),
        (with("GET a.example:80 HTTP/1.1", "X: 1"), "400"),
    ] {
        let answer = block_on(send(&server, request.as_bytes()));
        assert_eq!(
            status(&answer),
            want,
            "{:?}",
            request.chars().take(60).collect::<String>()
        );
    }
}
