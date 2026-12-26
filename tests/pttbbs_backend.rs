//! Runs the program `pttbbs-backend` against a server that answers like go-pttbbs.

mod common;

use std::fs;
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::process::ExitStatusExt;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use axum::Router;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use ed25519_dalek::SigningKey;
use ed25519_dalek::pkcs8::EncodePrivateKey;
use ed25519_dalek::pkcs8::spki::der::pem::LineEnding;
use mongodb::Database;
use mongodb::bson::{Document, doc};
use pttbbs_backend::api::gen_access_and_refresh_tokens;
use pttbbs_backend::app::init_all_config;
use pttbbs_backend::gocompat::{GoValue, Slice, json};
use pttbbs_backend::oidcop::new_provider;
use pttbbs_backend::pttbbs::api::{GetArticleResult, LoadGeneralBoardDetailsResult};
use pttbbs_backend::pttbbs::bbs::{BoardDetail, BoardSummary};
use pttbbs_backend::pttbbs::ptttype::{Bid, PERM_SYSOP};
use pttbbs_backend::pttbbs::types::Time4;
use pttbbs_backend::schema::{self, Client, UserDetail, update_client, update_user_detail};
use pttbbs_backend::types::CLIENT_TYPE_APP;
use tokio::io::{AsyncReadExt, AsyncWriteExt, copy_bidirectional};
use tokio::runtime::Runtime;
use tokio::sync::watch;

use common::{WorkDir, assert_contains, empty_database, mongo_dbname};

const BACKEND: &str = env!("CARGO_BIN_EXE_pttbbs-backend");
/// How long anything but a limit of the program may take on a busy machine.
const PATIENCE: Duration = Duration::from_secs(20);

fn wait_until(what: &str, mut is_true: impl FnMut() -> bool) {
    let start = Instant::now();
    while !is_true() {
        assert!(start.elapsed() < PATIENCE, "not in time: {what}");
        thread::sleep(Duration::from_millis(10));
    }
}

/// An address where nobody listens.
fn free_address() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().to_string()
}

/// A Redis whose first database is that of the run, because the config cannot name another one.
fn serve_redis(runtime: &Runtime) -> String {
    let database = std::env::var("PTTBBS_TEST_REDIS_DB").unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0");
    let listener = runtime.block_on(listener).unwrap();
    let address = listener.local_addr().unwrap().to_string();
    runtime.spawn(async move {
        while let Ok((mut client, _)) = listener.accept().await {
            let select = format!("SELECT {database}\r\n");
            tokio::spawn(async move {
                let mut redis = tokio::net::TcpStream::connect("127.0.0.1:6379").await?;
                redis.write_all(select.as_bytes()).await?;
                let mut answer = [0; 5];
                redis.read_exact(&mut answer).await?;
                assert_eq!(&answer, b"+OK\r\n");
                copy_bidirectional(&mut client, &mut redis).await
            });
        }
    });
    address
}

/// A go-pttbbs that keeps some answers back.
struct Upstream {
    prefix: String,
    requests: Arc<Mutex<Vec<String>>>,
    is_open: watch::Sender<bool>,
}

type Answer = fn(&str) -> Option<Vec<u8>>;

impl Upstream {
    /// `answer` gets the method and the target. A target that `is_held` waits for `release`.
    fn start(runtime: &Runtime, answer: Answer, is_held: fn(&str) -> bool) -> Self {
        let requests = Arc::<Mutex<Vec<String>>>::default();
        let is_open = watch::Sender::new(false);
        let handler = {
            let (requests, is_open) = (requests.clone(), is_open.clone());
            move |request: Request| {
                let target = format!("{} {}", request.method(), request.uri());
                requests.lock().unwrap().push(target.clone());
                let mut is_open = is_open.subscribe();
                async move {
                    if is_held(&target) {
                        let _ = is_open.wait_for(|is_open| *is_open).await;
                    }
                    match answer(&target) {
                        Some(json) => json.into_response(),
                        None => StatusCode::NOT_FOUND.into_response(),
                    }
                }
            }
        };
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0");
        let listener = runtime.block_on(listener).unwrap();
        let prefix = format!("http://{}/v1", listener.local_addr().unwrap());
        let router = Router::new().fallback(handler);
        runtime.spawn(axum::serve(listener, router).into_future());
        Upstream {
            prefix,
            requests,
            is_open,
        }
    }

    fn wait_for_request(&self, part: &str) {
        wait_until(part, || {
            let requests = self.requests.lock().unwrap();
            requests.iter().any(|request| request.contains(part))
        });
    }

    fn release(&self) {
        self.is_open.send_replace(true);
    }
}

/// Where the program listens and what it needs. Nobody answers as boardd, mand or PTT web.
struct Config {
    http_host: String,
    metrics_host: String,
    mongo_host: String,
    go_pttbbs: String,
    redis: String,
    more: &'static str,
}

impl Config {
    fn new(runtime: &Runtime) -> Self {
        Config {
            http_host: free_address(),
            metrics_host: String::new(),
            mongo_host: "127.0.0.1".into(),
            go_pttbbs: "http://127.0.0.1:1/v1".into(),
            redis: serve_redis(runtime),
            more: "",
        }
    }

    fn work_dir(&self, name: &str) -> WorkDir {
        let Config {
            http_host,
            metrics_host,
            mongo_host,
            go_pttbbs,
            redis,
            more,
        } = self;
        let mongo_dbname = mongo_dbname();
        let config = format!(
            "[pttbbs-backend:schema]\nMONGO_HOST = {mongo_host}\nMONGO_DBNAME = {mongo_dbname}\n\
             REDIS_HOST = {redis}\nREDIS_TIMEOUT_MILLI_TS = 5000\n\
             [pttbbs-backend:boardd]\nGRPC_HOST = 127.0.0.1:1\n\
             [pttbbs-backend:mand]\nGRPC_HOST = 127.0.0.1:1\n\
             [pttbbs-backend:types]\nHTTP_HOST = {http_host}\nMETRICS_HOST = {metrics_host}\n\
             GO_PTTBBS_PREFIX = {go_pttbbs}\nPTTWEB_HOTBOARD_URL = http://127.0.0.1:1/\n{more}\n"
        );
        WorkDir::new(name, &config)
    }
}

/// The running program. It is killed when this is dropped.
struct Backend {
    child: Child,
    log: Arc<Mutex<String>>,
    log_reader: Option<JoinHandle<()>>,
}

impl Backend {
    fn start(dir: &WorkDir) -> Self {
        let mut child = Command::new(BACKEND)
            .args(["-ini", "test.ini"])
            .current_dir(&dir.0)
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let log = Arc::<Mutex<String>>::default();
        let mut stderr = BufReader::new(child.stderr.take().unwrap());
        let shared = log.clone();
        let log_reader = thread::spawn(move || {
            let mut line = String::new();
            while stderr.read_line(&mut line).unwrap() > 0 {
                shared.lock().unwrap().push_str(&line);
                line.clear();
            }
        });
        Backend {
            child,
            log,
            log_reader: Some(log_reader),
        }
    }

    fn log(&self) -> String {
        self.log.lock().unwrap().clone()
    }

    fn wait_for_log(&mut self, part: &str) {
        let start = Instant::now();
        while !self.log().contains(part) {
            let status = self.child.try_wait().unwrap();
            assert_eq!(status, None, "{}", self.log());
            assert!(
                start.elapsed() < PATIENCE,
                "{part:?} is not in: {}",
                self.log()
            );
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn signal(&self, name: &str) {
        let pid = self.child.id().to_string();
        let status = Command::new("kill").args(["-s", name, &pid]).status();
        assert!(status.unwrap().success());
    }

    /// Waits for the end, and returns the whole log too.
    fn end(mut self) -> (ExitStatus, String) {
        let start = Instant::now();
        let status = loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                break status;
            }
            assert!(
                start.elapsed() < PATIENCE,
                "it does not end: {}",
                self.log()
            );
            thread::sleep(Duration::from_millis(10));
        };
        self.log_reader.take().unwrap().join().unwrap();
        (status, self.log())
    }
}

impl Drop for Backend {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn send(address: &str, request: &str) -> TcpStream {
    let mut connection = TcpStream::connect(address).unwrap();
    connection.set_read_timeout(Some(PATIENCE)).unwrap();
    connection.write_all(request.as_bytes()).unwrap();
    connection
}

fn get(address: &str, target: &str) -> TcpStream {
    let request = format!("GET {target} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n");
    send(address, &request)
}

fn read_all(mut connection: TcpStream) -> String {
    let mut answer = Vec::new();
    connection.read_to_end(&mut answer).unwrap();
    String::from_utf8(answer).unwrap()
}

fn to_json(value: impl GoValue) -> Option<Vec<u8>> {
    Some(json::to_vec(&value).unwrap())
}

fn board(bid: i32, brdname: &str) -> Option<BoardDetail> {
    Some(BoardDetail {
        bboard_id: format!("{bid}_{brdname}").as_str().into(),
        brdname: brdname.into(),
        bid: Bid(bid),
        ..Default::default()
    })
}

const N_COMMENTS: usize = 150;

fn article_with_comments() -> GetArticleResult {
    let mut content = b"\xa7@\xaa\xcc: SYSOP () \xac\xdd\xaaO: WhoAmI\n\xbc\xd0\xc3D: test\n\
        \xae\xc9\xb6\xa1: Sat Dec 19 22:35:04 2020\n\ntext\n\n--\n\
        \xa1\xb0 \xb5o\xabH\xaf\xb8: \xa7\xe5\xbd\xf0\xbd\xf0 docker(pttdocker.test), \
        \xa8\xd3\xa6\xdb: 172.22.0.1\n"
        .to_vec();
    for number in 0..N_COMMENTS {
        content.extend(b"\x1b[1;37m\xb1\xc0 \x1b[33mSYSOP\x1b[m\x1b[33m:");
        content.extend(format!("{number:<53}\x1b[m 12/19 22:36\n").as_bytes());
    }
    GetArticleResult {
        mtime: Time4(1_608_388_624),
        content: content.into(),
        ..Default::default()
    }
}

/// Two pages of boards, a new board, and an article.
fn answer_before_the_end(request: &str) -> Option<Vec<u8>> {
    let boards = |boards: &[Option<BoardDetail>], next_idx: &str| {
        to_json(LoadGeneralBoardDetailsResult {
            boards: boards.to_vec().into(),
            next_idx: next_idx.into(),
        })
    };
    if request.starts_with("GET /v1/boards/detail?") {
        return match request.contains(SECOND_PAGE) {
            true => boards(&[board(12, "Later")], ""),
            false => boards(&[board(10, "WhoAmI")], SECOND_PAGE),
        };
    }
    if request.starts_with(ARTICLE) {
        return to_json(article_with_comments());
    }
    (request == NEW_BOARD).then_some(to_json(BoardSummary {
        bid: Bid(13),
        bboard_id: "13_New".into(),
        brdname: "New".into(),
        ..Default::default()
    }))?
}

const SECOND_PAGE: &str = "later";
const ARTICLE: &str = "GET /v1/board/10_WhoAmI/article/1VrooM22?";
const NEW_BOARD: &str = "POST /v1/class/2/board";

fn is_held(request: &str) -> bool {
    [SECOND_PAGE, ARTICLE, NEW_BOARD]
        .iter()
        .any(|held| request.contains(held))
}

/// Logs in as SYSOP with the config and the databases of the program.
async fn log_in(dir: &WorkDir) -> String {
    std::env::set_current_dir(&dir.0).unwrap();
    init_all_config("test.ini").unwrap();
    schema::init().await.unwrap();
    new_provider().unwrap();
    let user = UserDetail {
        user_id: "SYSOP".into(),
        username: "SYSOP".into(),
        userlevel: PERM_SYSOP,
        over18: true,
        ..Default::default()
    };
    update_user_detail(&user).await.unwrap();
    // This type of client does not have to send a CSRF token too.
    let client_type = CLIENT_TYPE_APP.into();
    let address = "localhost".to_string();
    let client = Client::new("test-app".into(), client_type, Slice::default(), address);
    update_client(&client).await.unwrap();
    let tokens = gen_access_and_refresh_tokens("SYSOP", "test-app", "");
    tokens.await.unwrap().access_token
}

fn count(runtime: &Runtime, database: &Database, collection: &str) -> u64 {
    let collection = database.collection::<Document>(collection);
    let count = collection.count_documents(doc! {});
    runtime.block_on(count.into_future()).unwrap()
}

/// A client that is gone when the server answers.
fn reset(runtime: &Runtime, connection: TcpStream) {
    let _runtime = runtime.enter();
    connection.set_nonblocking(true).unwrap();
    let connection = tokio::net::TcpStream::from_std(connection).unwrap();
    connection.set_zero_linger().unwrap();
}

fn locks(redis: &str) -> Vec<String> {
    let redis = redis::Client::open(format!("redis://{redis}")).unwrap();
    let mut redis = redis.get_connection().unwrap();
    let mut keys = redis::cmd("KEYS");
    keys.arg("lock:a:*").query(&mut redis).unwrap()
}

#[test]
fn what_has_begun_is_done_before_the_program_ends() {
    let runtime = Runtime::new().unwrap();
    let key_file = concat!(env!("CARGO_TARGET_TMPDIR"), "/pttbbs_backend.pem");
    let key = SigningKey::from_bytes(&[7; 32]).to_pkcs8_pem(LineEnding::LF);
    fs::write(key_file, key.unwrap()).unwrap();
    // `log_in` stays connected to the first one.
    let redis = serve_redis(&runtime);
    for is_client_gone in [false, true] {
        let (_guard, database) = empty_database(&runtime);
        let article = doc! { "bid": "10_WhoAmI", "aid": "1VrooM22", "owner": "SYSOP" };
        let articles = database.collection("article");
        runtime
            .block_on(articles.insert_one(article).into_future())
            .unwrap();
        let upstream = Upstream::start(&runtime, answer_before_the_end, is_held);
        let config = Config {
            go_pttbbs: upstream.prefix.clone(),
            redis: redis.clone(),
            more: concat!(
                "OIDC_OP_SIGNING_KEY_FILE = ",
                env!("CARGO_TARGET_TMPDIR"),
                "/pttbbs_backend.pem"
            ),
            ..Config::new(&runtime)
        };
        let address = &config.http_host;
        let dir = config.work_dir("work");
        let mut backend = Backend::start(&dir);
        upstream.wait_for_request(SECOND_PAGE);

        let token = runtime.block_on(log_in(&dir));
        let send = |method: &str, target: &str, body: &str| {
            let request = format!(
                "{method} /api{target} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\
                 Authorization: Bearer {token}\r\nContent-Type: application/json\r\n\
                 Content-Length: {}\r\n\r\n{body}",
                body.len()
            );
            send(address, &request)
        };
        let post = send("POST", "/class/2/board", r#"{"brdname":"New"}"#);
        upstream.wait_for_request(NEW_BOARD);
        let read = send("GET", "/board/WhoAmI/article/M.1607937174.A.082", "");
        upstream.wait_for_request(ARTICLE);
        assert_eq!(locks(&redis), ["lock:a:10_WhoAmI:1VrooM22"]);
        let mut waiting = vec![post, read];
        if is_client_gone {
            for connection in waiting.drain(..) {
                reset(&runtime, connection);
            }
        }
        backend.signal("TERM");
        backend.wait_for_log("Received SIGTERM. Shutting down...");
        wait_until("no new connections", || {
            TcpStream::connect(address).is_err_and(|e| e.kind() == ErrorKind::ConnectionRefused)
        });
        // The queue would close now if nobody waited for the requests.
        thread::sleep(Duration::from_millis(500));
        assert_eq!(count(&runtime, &database, "board"), 1);
        assert_eq!(count(&runtime, &database, "comment"), 0);
        upstream.release();

        for answer in waiting {
            let answer = read_all(answer);
            assert!(answer.starts_with("HTTP/1.1 200 "), "{answer}");
        }
        let (status, log) = backend.end();
        assert_eq!(status.code(), Some(0), "{log}");
        assert_contains(&log, "All jobs completed successfully");
        assert_eq!(count(&runtime, &database, "board"), 3, "{log}");
        let comments = count(&runtime, &database, "comment");
        assert_eq!(comments, N_COMMENTS as u64, "{log}");
        assert!(locks(&redis).is_empty(), "{log}");
    }
}

/// Keeps every answer back that a test asks for.
fn is_general_boards(request: &str) -> bool {
    request.starts_with("GET /v1/boards?")
}

#[test]
fn a_request_has_5_seconds_after_the_signal() {
    let runtime = Runtime::new().unwrap();
    let _database = empty_database(&runtime);
    let upstream = Upstream::start(&runtime, |_| None, is_general_boards);
    let config = Config {
        go_pttbbs: upstream.prefix.clone(),
        ..Config::new(&runtime)
    };
    let mut backend = Backend::start(&config.work_dir("5-seconds"));
    backend.wait_for_log("RetryLoadGeneralBoards: to sleep 1 min");
    let request = "GET /robots.txt HTTP/1.1\r\nHost: a\r\n\r\n";
    let mut idle = send(&config.http_host, request);
    idle.read_exact(&mut [0; 12]).unwrap();
    let held = get(&config.http_host, "/api/boards");
    upstream.wait_for_request("GET /v1/boards?");

    let start = Instant::now();
    backend.signal("INT");
    read_all(idle);
    assert!(
        start.elapsed() < Duration::from_secs(4),
        "{:?}",
        start.elapsed()
    );
    let (status, log) = backend.end();
    let elapsed = start.elapsed();
    assert!((5..10).contains(&elapsed.as_secs()), "{elapsed:?}");
    assert_eq!(status.code(), Some(0), "{log}");
    assert_contains(&log, "Received SIGINT. Shutting down...");
    assert_contains(&log, "All jobs completed successfully");
    assert_eq!(read_all(held), "");
}

#[test]
fn the_second_signal_ends_the_program_at_once() {
    let runtime = Runtime::new().unwrap();
    let _database = empty_database(&runtime);
    let upstream = Upstream::start(&runtime, |_| None, is_general_boards);
    let config = Config {
        go_pttbbs: upstream.prefix.clone(),
        ..Config::new(&runtime)
    };
    let dir = config.work_dir("second-signal");
    for (first, second, number) in [("TERM", "INT", 2), ("INT", "TERM", 15)] {
        let mut backend = Backend::start(&dir);
        backend.wait_for_log("RetryLoadGeneralBoards: to sleep 1 min");
        backend.signal("TSTP");
        backend.wait_for_log("Received stopped.");
        let _held = get(&config.http_host, "/api/boards");
        upstream.wait_for_request("GET /v1/boards?");
        upstream.requests.lock().unwrap().clear();
        backend.signal(first);
        backend.wait_for_log(&format!("Received SIG{first}. Shutting down..."));

        let start = Instant::now();
        backend.signal(second);
        let (status, log) = backend.end();
        assert_eq!(status.signal(), Some(number), "{status} {log}");
        assert!(
            start.elapsed() < Duration::from_secs(4),
            "{:?}",
            start.elapsed()
        );
    }
}

#[test]
fn a_signal_during_the_start_ends_the_program() {
    let runtime = Runtime::new().unwrap();
    // It accepts connections, but never answers.
    let mongo = TcpListener::bind("127.0.0.1:0").unwrap();
    let mongo_port = mongo.local_addr().unwrap().port();
    let config = Config {
        mongo_host: format!("127.0.0.1\nMONGO_PORT = {mongo_port}"),
        ..Config::new(&runtime)
    };
    let backend = Backend::start(&config.work_dir("signal-at-start"));
    let _connection = mongo.accept().unwrap();
    backend.signal("TERM");
    let (status, log) = backend.end();
    assert_eq!(status.signal(), Some(15), "{status} {log}");
}

#[test]
fn everybody_is_a_guest_if_the_config_says_so() {
    let runtime = Runtime::new().unwrap();
    let _database = empty_database(&runtime);
    let config = Config {
        metrics_host: free_address(),
        more: "IS_ALL_GUEST = true",
        ..Config::new(&runtime)
    };
    let mut backend = Backend::start(&config.work_dir("guest"));
    let metrics_host = &config.metrics_host;
    backend.wait_for_log(&format!(
        "main: serving metrics: addr: {metrics_host} path: /metrics"
    ));
    let log = backend.log();
    assert_contains(
        &log,
        "initMain: done: MAX_USERS: 2000 MAX_ACTIVE: 512 MAX_BOARD: 20000 HOTBOARDCACHE: 128",
    );
    assert_contains(&log, "main: IS_ALL_GUEST: true");

    let answer = read_all(get(&config.http_host, "/api/userid"));
    assert!(answer.starts_with("HTTP/1.1 200 "), "{answer}");
    let answer = read_all(get(metrics_host, "/metrics"));
    assert!(answer.starts_with("HTTP/1.1 200 "), "{answer}");
    assert_contains(&answer, "pttbbs_backend_build_info{");
    // Only the API has the routes of the frontend.
    let answer = read_all(get(metrics_host, "/api/userid"));
    assert!(answer.starts_with("HTTP/1.1 404 "), "{answer}");

    backend.signal("TERM");
    let (status, log) = backend.end();
    assert_eq!(status.code(), Some(0), "{log}");
}

#[test]
fn the_program_ends_when_it_cannot_start() {
    let runtime = Runtime::new().unwrap();
    let _database = empty_database(&runtime);
    let occupied = TcpListener::bind("127.0.0.1:0").unwrap();
    let occupied = occupied.local_addr().unwrap().to_string();
    let config = |http_host: &str, metrics_host: &str, mongo_host: &str, more| Config {
        http_host: http_host.into(),
        metrics_host: metrics_host.into(),
        mongo_host: mongo_host.into(),
        more,
        ..Config::new(&runtime)
    };
    let free = &*free_address();
    let mongo = "127.0.0.1";
    // The port of the config ends up in an option that the driver ignores.
    let no_mongo = "127.0.0.1:1/?serverSelectionTimeoutMS=100&appName=a";
    let in_use = "bind: address already in use";
    let cases = [
        (
            config(free, "", no_mongo, ""),
            1,
            "unable to initMain: e: ".to_string(),
        ),
        (
            config(&occupied, "", mongo, ""),
            1,
            format!(
                "main: unable to ListenAndServe: addr: {occupied} e: listen tcp {occupied}: {in_use}"
            ),
        ),
        (
            config(free, &occupied, mongo, ""),
            1,
            format!(
                "main: unable to serve metrics: addr: {occupied} e: listen tcp {occupied}: {in_use}"
            ),
        ),
        (
            config(free, "", mongo, "[pttbbs-backend:queue]\nWORKER_NUM = 0"),
            1,
            "queue: WORKER_NUM must be positive".to_string(),
        ),
        (
            config(free, "", mongo, "ALLOW_ORIGINS = a"),
            2,
            "panic: ".to_string(),
        ),
    ];
    for (config, code, error) in cases {
        let backend = Backend::start(&config.work_dir("failed-start"));
        let (status, log) = backend.end();
        assert_eq!(status.code(), Some(code), "{log}");
        assert_contains(&log, &error);
        if code == 1 {
            let line = log.lines().last().unwrap();
            assert!(line.contains(" level=fatal msg="), "{log}");
        }
    }
}
