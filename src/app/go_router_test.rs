//! Compares the routers of both modes with what `tools/export-fixtures router` has recorded.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::fs::{File, Permissions, create_dir_all, set_permissions};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::PathBuf;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, UNIX_EPOCH};

use base64::Engine as _;
use base64::prelude::BASE64_STANDARD;
use regex::Regex;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tokio::io::{AsyncBufRead, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;

use super::router::init_gin;
use super::testinit::{AccessLog, Answer, Server, ServiceState, list, log_in, set_up_service};
use crate::api::testinit::{AllGuestMode, enable_all_guest_mode};
use crate::testutil::block_on;
use crate::testutil::fixture::json;
use crate::testutil::http_server::{self, HttpServer};
use crate::testutil::raw_http::read_message;
use crate::types::{ALLOW_ORIGINS, AUTH_RATE_LIMIT_PER_IP, STATIC_DIR, ZK_PREFIX};

const HOST: &str = "backend.example:3457";
/// The longest body that is written down.
const LONGEST: usize = 600;

pub(super) struct Mode {
    _all_guest: Option<AllGuestMode>,
    _service: ServiceState,
}

/// The settings of `rustEachMode`.
pub(super) fn set_up_mode(mode: &str) -> Mode {
    let service = set_up_service();
    let is_all_guest = mode == "all guest";
    ALLOW_ORIGINS.set(if is_all_guest {
        list(&["*"])
    } else {
        list(&["http://a.example", "https://B.example:8443"])
    });
    Mode {
        _all_guest: is_all_guest.then(enable_all_guest_mode),
        _service: service,
    }
}

#[derive(Debug, Deserialize)]
struct RecordedRoute {
    method: String,
    path: String,
    handler: String,
}

/// What the name of the Rust handler contains.
fn rust_handler(go_handler: &str) -> String {
    if let Some(wrapper) = go_handler.strip_prefix("api.") {
        return wrapper.to_lowercase();
    }
    let names = [
        ("oidcop.InitGinRouter.", "initoidcroutes"),
        ("ZKProxyWrapper", "initgincore"),
        ("createStaticHandler", "directory"),
        ("StaticFile", "file"),
    ];
    let mut names = names.iter();
    let found = names.find(|(name, _)| go_handler.contains(name));
    found
        .unwrap_or_else(|| panic!("{go_handler}"))
        .1
        .to_string()
}

#[test]
fn the_routes_are_those_of_go() {
    let recorded: BTreeMap<String, Vec<RecordedRoute>> = json("router/routes.json");
    for (mode, count) in [("core", 92), ("all guest", 40)] {
        let _mode = set_up_mode(mode);
        let engine = init_gin().unwrap();
        let routes = engine.routes().map(|route| {
            let handler = route.handler.replace('_', "").to_lowercase();
            let names = handler.split(|c: char| !c.is_ascii_alphanumeric());
            let names: Vec<String> = names.map(str::to_string).collect();
            (format!("{} {}", route.path, route.method), names)
        });
        let mut routes: Vec<_> = routes.collect();
        routes.sort();

        let expected = &recorded[mode];
        assert_eq!(expected.len(), count);
        let paths: Vec<&String> = routes.iter().map(|(path, _)| path).collect();
        let expected_paths = expected
            .iter()
            .map(|each| format!("{} {}", each.path, each.method));
        assert_eq!(
            paths,
            expected_paths
                .collect::<Vec<_>>()
                .iter()
                .collect::<Vec<_>>()
        );
        for ((path, names), each) in routes.iter().zip(expected) {
            let handler = rust_handler(&each.handler);
            assert!(names.contains(&handler), "{path}: {names:?} {handler}");
        }
    }
}

#[derive(Deserialize)]
struct Requests {
    files: Vec<RecordedFile>,
    answers: Vec<Answer>,
    groups: Vec<Group>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct RecordedFile {
    path: String,
    content: String,
    times: usize,
    modified: i64,
    target: String,
    closed: bool,
    is_directory: bool,
}

#[derive(Deserialize)]
struct Group {
    mode: String,
    name: String,
    requests: Vec<RecordedRequest>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct RecordedRequest {
    raw: String,
    line: String,
    headers: Vec<String>,
    body: String,
    ends: bool,
    answer: i64,
    log: String,
    upstream: String,
}

impl RecordedRequest {
    fn bytes(&self, token: &str) -> Vec<u8> {
        if !self.raw.is_empty() {
            return BASE64_STANDARD.decode(&self.raw).unwrap();
        }
        let mut head = format!(
            "{} HTTP/1.1\r\nHost: {HOST}\r\nConnection: close\r\n",
            self.line
        );
        for header in &self.headers {
            write!(head, "{header}\r\n").unwrap();
        }
        if !self.body.is_empty() {
            write!(head, "Content-Length: {}\r\n", self.body.len()).unwrap();
        }
        let text = format!("{head}\r\n{}", self.body);
        text.replace("{token}", token).into_bytes()
    }
}

/// The files of `rustMakeTree`.
struct Tree {
    root: PathBuf,
    closed: Vec<PathBuf>,
}

impl Tree {
    fn make(files: &[RecordedFile]) -> Self {
        let root = std::env::temp_dir().join(format!("pttbbs-router-{}", std::process::id()));
        create_dir_all(&root).unwrap();
        let root = root.canonicalize().unwrap();
        let mut closed = Vec::new();
        for each in files {
            let path = root.join(&each.path);
            create_dir_all(path.parent().unwrap()).unwrap();
            if !each.target.is_empty() {
                let target = each.target.replace("{directory}", root.to_str().unwrap());
                symlink(target, path).unwrap();
                continue;
            }
            if !each.is_directory {
                std::fs::write(&path, each.content.repeat(each.times)).unwrap();
            }
            let modified = Duration::from_nanos(each.modified.unsigned_abs());
            let modified = if each.modified < 0 {
                UNIX_EPOCH - modified
            } else {
                UNIX_EPOCH + modified
            };
            File::open(&path).unwrap().set_modified(modified).unwrap();
            if each.closed {
                set_permissions(&path, Permissions::from_mode(0o0)).unwrap();
                closed.push(path);
            }
        }
        Tree { root, closed }
    }

    fn static_dir(&self) -> String {
        self.root.join("www/site").to_str().unwrap().to_string()
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        for path in &self.closed {
            let _ = set_permissions(path, Permissions::from_mode(0o755));
        }
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// `rustNormal`.
fn normal(text: &str) -> String {
    static VARYING: LazyLock<[(Regex, &str); 3]> = LazyLock::new(|| {
        [
            (r"eyJ[\w-]+\.[\w-]+\.[\w-]+", "JWT"),
            ("[0-9a-f]{60}", "BOUNDARY"),
            (r"\b\d{10}(\d{9})?\b", "TIME"),
        ]
        .map(|(regex, name)| (Regex::new(regex).unwrap(), name))
    });
    VARYING
        .iter()
        .fold(text.to_string(), |text, (regex, name)| {
            regex.replace_all(&text, *name).into_owned()
        })
}

pub(super) fn normal_log(log: &str) -> String {
    static TIMES: LazyLock<Regex> = LazyLock::new(|| {
        let line = r"(?m)^\[GIN\] \d{4}/\d\d/\d\d - \d\d:\d\d:\d\d \| (\d+) \| .{8,}? \|";
        Regex::new(line).unwrap()
    });
    TIMES.replace_all(log, "$1 |").into_owned()
}

/// `rustSend`.
async fn send(address: &str, request: &[u8], ends: bool) -> Option<Answer> {
    let mut stream = BufReader::new(TcpStream::connect(address).await.unwrap());
    stream.write_all(request).await.unwrap();
    if ends {
        stream.shutdown().await.unwrap();
    }
    let method = request.split(|c| *c == b' ').next().unwrap();
    let method = std::str::from_utf8(method).unwrap();
    Some(read_answer(&mut stream, method).await?.0)
}

/// The next answer, and whether it says that the connection ends after it.
pub(super) async fn read_answer(
    stream: &mut (impl AsyncBufRead + Unpin),
    method: &str,
) -> Option<(Answer, bool)> {
    let message = read_message(stream, Some(method)).await?;
    assert!(!message.is_cut);
    let closes = match message.start.starts_with("HTTP/1.0") {
        true => message.header("connection") != "keep-alive",
        false => message.header("connection") == "close",
    };

    let headers = message.headers.into_iter();
    let headers = headers
        .filter(|(name, _)| !["date", "connection", "transfer-encoding"].contains(&&**name))
        .map(|(name, value)| (name, normal(&value)));
    let mut body = match std::str::from_utf8(&message.body) {
        Ok(body) => normal(body).into_bytes(),
        Err(_) => message.body.clone(),
    };
    if body.len() > LONGEST || std::str::from_utf8(&body).is_err() {
        let digest = Sha256::digest(&body);
        let digest: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        body = format!("sha256 {digest} of {}", message.body.len()).into_bytes();
    }
    let answer = Answer {
        status: message.start.split(' ').nth(1)?.parse().unwrap(),
        headers: headers.collect(),
        body: String::from_utf8(body).unwrap(),
    };
    Some((answer, closes))
}

/// Go does not always tell the length of a body, and Rust more often.
pub(super) fn remove_unknown_length(got: &mut Answer, expected: &Answer) {
    if expected.header("content-length").is_empty() {
        got.headers.retain(|(name, _)| name != "content-length");
    }
}

fn start_verifier() -> (HttpServer, Arc<Mutex<String>>) {
    let received = Arc::<Mutex<String>>::default();
    let shared = received.clone();
    let server = HttpServer::start(move |request| {
        *shared.lock().unwrap() = format!(
            "{} {} user={} for={} authorization={:?} {}",
            request.method,
            request.target,
            request.header("PTTBBS_USER_ID"),
            request.header("X-Forwarded-For"),
            request.header("Authorization"),
            request.body
        );
        http_server::Answer {
            headers: vec![
                ("X-Frame-Options", "DENY".to_string()),
                ("Vary", "Accept".to_string()),
                ("X-Verifier", "yes".to_string()),
                (
                    "Access-Control-Allow-Origin",
                    "http://verifier.example".into(),
                ),
                ("Content-Type", "application/json".to_string()),
            ],
            ..http_server::Answer::new(200, r#"{"verified":false}"#)
        }
    });
    (server, received)
}

/// The differences that `docs/differences.md` describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Difference {
    /// hyper refuses the request before the router sees it.
    Refused,
    /// The part of the target from a `#` on is dropped.
    Fragment,
    /// The JSON of a login is complete, but the body is broken after it. This is the error.
    BrokenBody(&'static str),
    /// hyper sends no body to `CONNECT`.
    Connect,
}

fn difference(request: &[u8]) -> Option<Difference> {
    let line = request.split(|c| *c == b'\r').next().unwrap();
    let Ok(line) = std::str::from_utf8(line) else {
        return Some(Difference::Refused);
    };
    let (path, query) = line.split_once('?').unwrap_or((line, ""));
    if path.contains(['<', '>', '`']) || query.contains(['"', '<', '>']) {
        return Some(Difference::Refused);
    }
    if last_encoding(request).is_some_and(|last| !last.eq_ignore_ascii_case(b"chunked")) {
        return Some(Difference::Refused);
    }
    if line.contains('#') {
        return Some(Difference::Fragment);
    }
    if line.starts_with("CONNECT") {
        return Some(Difference::Connect);
    }
    let body = request.windows(4).position(|each| each == b"\r\n\r\n");
    let body = &request[body.unwrap() + 4..];
    if body == b"2\r\n{}\r\nzz\r\n\r\n" {
        return Some(Difference::BrokenBody(
            "error reading a body from connection",
        ));
    }
    let is_cut = contains(request, b"Length: 20\r\n") && body == b"{}";
    is_cut.then_some(Difference::BrokenBody("unexpected EOF"))
}

/// The last one that the headers `Transfer-Encoding` name.
fn last_encoding(request: &[u8]) -> Option<&[u8]> {
    let lines = request.split(|c| *c == b'\n');
    let mut values = lines.filter_map(|line| line.strip_prefix(b"Transfer-Encoding:"));
    let last = values.next_back()?.rsplit(|c| *c == b',').next();
    last.map(<[u8]>::trim_ascii)
}

fn contains(text: &[u8], part: &[u8]) -> bool {
    text.windows(part.len()).any(|each| each == part)
}

#[derive(Debug, Clone, PartialEq)]
struct Outcome {
    answer: Option<Answer>,
    log: String,
    upstream: String,
}

impl Outcome {
    /// What Rust answers in place of this outcome in Go.
    fn with(mut self, difference: Difference) -> Self {
        let answer = self.answer.as_mut().unwrap();
        match difference {
            Difference::Refused => return Outcome::refused(),
            Difference::Fragment => {
                let (path, _) = self.log.split_once('#').unwrap();
                self.log = format!("{}\"\n", path.trim_end_matches('?'));
            }
            Difference::BrokenBody(message) => {
                answer.status = 400;
                answer.body = answer.body.replace("login failed", message);
                let length = answer.body.len().to_string();
                let mut headers = answer.headers.iter_mut();
                headers
                    .find(|(name, _)| name == "content-length")
                    .unwrap()
                    .1 = length;
                self.log = self.log.replacen("401", "400", 1);
            }
            Difference::Connect => answer.body.clear(),
        }
        self
    }

    fn refused() -> Self {
        Outcome {
            answer: Some(Answer {
                status: 400,
                headers: Vec::new(),
                body: String::new(),
            }),
            log: String::new(),
            upstream: String::new(),
        }
    }

    /// Go names a reason when `net/http` refuses a request. hyper refuses some of them, too.
    fn is_refused_by_both(&self, go: &Outcome) -> bool {
        let answer = go.answer.as_ref();
        *self == Outcome::refused()
            && go.log.is_empty()
            && answer.is_some_and(|go| {
                go.status == 400 && go.body.starts_with("400 Bad Request")
                    || go.status == 505 && go.body.starts_with("505 HTTP Version Not Supported")
            })
    }
}

/// The settings and servers of one mode.
struct Replay {
    server: Server,
    log: AccessLog,
    upstream: Arc<Mutex<String>>,
    token: String,
}

impl Replay {
    fn send(&self, request: &[u8], ends: bool) -> Outcome {
        Outcome {
            answer: block_on(send(&self.server.address, request, ends)),
            log: normal_log(&self.log.take()),
            upstream: std::mem::take(&mut *self.upstream.lock().unwrap()),
        }
    }

    /// How the outcome differs from the recorded one.
    fn compare(&self, request: &RecordedRequest, answers: &[Answer]) -> Option<String> {
        let bytes = request.bytes(&self.token);
        let answer = usize::try_from(request.answer).ok();
        let mut expected = Outcome {
            answer: answer.map(|index| answers[index].clone()),
            log: request.log.clone(),
            upstream: request.upstream.clone(),
        };
        let mut got = self.send(&bytes, request.ends);
        let is_login = expected.answer.as_ref().is_some_and(|go| go.status == 401);
        let difference = difference(&bytes);
        let is_broken_body = |each: &Difference| matches!(each, Difference::BrokenBody(_));
        let difference = difference.filter(|each| !is_broken_body(each) || is_login);
        if let Some(difference) = difference {
            expected = expected.with(difference);
            if is_broken_body(&difference) {
                // Go has counted a failed login.
                let whole = RecordedRequest {
                    line: "POST /api/account/login".into(),
                    body: "{}".into(),
                    ..RecordedRequest::default()
                };
                let counted = self.send(&whole.bytes(""), false);
                assert_eq!(counted.answer.unwrap().status, 401);
            }
        }
        if let (Some(got), Some(expected)) = (&mut got.answer, &expected.answer) {
            remove_unknown_length(got, expected);
        }
        if got.is_refused_by_both(&expected) {
            return None;
        }
        (got != expected).then(|| {
            let shown = String::from_utf8_lossy(&bytes);
            let shown: String = shown.chars().take(400).collect();
            format!("{shown:?}\n  got  {got:?}\n  want {expected:?}")
        })
    }
}

#[test]
fn the_answers_are_those_of_go() {
    let recorded: Requests = json("router/requests.json");
    let tree = Tree::make(&recorded.files);
    let (verifier, upstream) = start_verifier();

    let mut count = 0;
    let mut differences = Vec::new();
    for mode in ["core", "all guest"] {
        let _mode = set_up_mode(mode);
        STATIC_DIR.set(tree.static_dir());
        ZK_PREFIX.set(verifier.url.clone());
        let log = AccessLog::default();
        let mut engine = init_gin().unwrap();
        engine.log_to(log.output());
        let replay = Replay {
            server: Server::start(engine),
            log,
            upstream: upstream.clone(),
            token: match mode {
                "core" => block_on(log_in()),
                _ => String::new(),
            },
        };

        for group in recorded.groups.iter().filter(|group| group.mode == mode) {
            if group.name == "limits" {
                AUTH_RATE_LIMIT_PER_IP.set(2);
            }
            for request in &group.requests {
                count += 1;
                let difference = replay.compare(request, &recorded.answers);
                let place = format!("{mode}, {}", group.name);
                differences.extend(difference.map(|text| format!("{place}: {text}")));
            }
            AUTH_RATE_LIMIT_PER_IP.set(1_000_000);
        }
    }
    assert_eq!(count, 3810);
    assert!(
        differences.is_empty(),
        "{} of {count}:\n{}",
        differences.len(),
        differences[..differences.len().min(20)].join("\n")
    );
}
