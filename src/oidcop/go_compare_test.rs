//! Runs the same steps with the Go and the Rust version and writes down what can be seen of each:
//! the answer and the commands that Redis and MongoDB get. Values that are random and times are
//! replaced, so that the records of two runs can be compared.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

use axum::Router;
use axum::body::Body;
use axum::extract::Request;
use mongodb::Database;
use mongodb::bson::{Document, doc};
use regex::{Captures, Regex};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tower_http::catch_panic::CatchPanicLayer;

use super::go_calls_test::call;
use super::go_flows_test::seed;
use super::op::response::empty;
use super::profile::{Profile, take_profile};
use super::server::Provider;
use super::testinit::{PackageTestState, setup_test};
use super::{PROVIDER, handle, new_provider};
use crate::gocompat::base64::Encoding;
use crate::gocompat::time::{self, Duration, Time};
use crate::testutil::go_server::GoServer;
use crate::testutil::{REDIS_ADDRESS, block_on, mongo_database, redis_connection, redis_db};
use crate::types::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Version {
    Go,
    Rust,
}

use Version::{Go, Rust};

/// Both versions on the databases of this run, with the same configuration.
pub struct Versions {
    go: GoServer,
    rust: JoinHandle<()>,
    rust_address: String,
    provider: Arc<Provider>,
    _state: PackageTestState,
}

impl Versions {
    pub fn start() -> Self {
        let state = setup_test();
        let go = GoServer::start("http://127.0.0.1:1");
        // The same as in `tools/oidcop/serve_test.go`.
        EXPIRE_OIDC_AUTH_REQUEST_TS_DURATION.set(Duration::from_secs(300));
        ACCESS_TOKEN_EXPIRE_TS_DURATION.set(Duration::from_secs(1000));
        REFRESH_TOKEN_EXPIRE_TS_DURATION.set(Duration::from_secs(2000));
        OIDC_OP_ISSUER.set("http://op.test".to_string());
        OIDC_OP_KEY.set("test-only-op-key".to_string());
        OIDC_OP_KEY_ID.set("test-only-op-key-id".to_string());
        OIDC_OP_POST_LOGOUT_URL.set("http://op.test/bye".to_string());
        OIDC_OP_SIGNING_KEY_FILE.set(go.signing_key_file.to_str().unwrap().to_string());
        let provider = new_provider().unwrap();

        let served = provider.clone();
        let router = Router::new()
            .fallback(async move |request: Request<Body>| handle(served.clone(), request).await)
            .layer(CatchPanicLayer::custom(|_| {
                empty(axum::http::StatusCode::INTERNAL_SERVER_ERROR)
            }));
        let listener = block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
        let rust_address = listener.local_addr().unwrap().to_string();
        let rust =
            crate::testutil::spawn(async move { axum::serve(listener, router).await.unwrap() });
        Versions {
            go,
            rust,
            rust_address,
            provider,
            _state: state,
        }
    }

    pub fn address(&self, version: Version) -> &str {
        match version {
            Go => &self.go.op,
            Rust => &self.rust_address,
        }
    }

    /// Runs the steps with each version alone, and with both in turns, where one version uses what
    /// the other one has issued and stored. Every run has to leave the same record.
    pub fn compare(&self, steps: impl AsyncFn(&mut Run<'_>)) {
        let expected = self.record(&[Go], &steps);
        for turns in [&[Rust][..], &[Go, Rust], &[Rust, Go]] {
            let actual = self.record(turns, &steps);
            for (actual, expected) in actual.iter().zip(&expected) {
                assert!(actual == expected, "{turns:?}\n{actual}\n\n{expected}");
            }
            assert_eq!(actual.len(), expected.len());
        }
    }

    fn record(&self, turns: &[Version], steps: &impl AsyncFn(&mut Run<'_>)) -> Vec<String> {
        block_on(async {
            let database = mongo_database().await;
            empty_databases(&database).await;
            seed(&database).await;
        });
        let _profile = Profile::start();
        block_on(async {
            let mut run = Run {
                versions: self,
                turns: turns.iter().copied().cycle().take(100_000).collect(),
                database: mongo_database().await,
                redis_commands: RedisCommands::start().await,
                labels: Labels::default(),
                record: Vec::new(),
                verifier: String::new(),
            };
            steps(&mut run).await;
            run.record
        })
    }
}

impl Drop for Versions {
    fn drop(&mut self) {
        self.rust.abort();
        PROVIDER.reset();
        EXPIRE_OIDC_AUTH_REQUEST_TS_DURATION.reset();
        ACCESS_TOKEN_EXPIRE_TS_DURATION.reset();
        REFRESH_TOKEN_EXPIRE_TS_DURATION.reset();
        OIDC_OP_ISSUER.reset();
        OIDC_OP_KEY.reset();
        OIDC_OP_KEY_ID.reset();
        OIDC_OP_POST_LOGOUT_URL.reset();
        OIDC_OP_SIGNING_KEY_FILE.reset();
    }
}

/// Keeps the collections, since both versions have opened them.
async fn empty_databases(database: &Database) {
    for name in ["client", "oidc_key", "user", "user_email"] {
        let collection = database.collection::<Document>(name);
        collection.delete_many(doc! {}).await.unwrap();
    }
    let mut redis = redis_connection().await;
    let () = redis::cmd("FLUSHDB").query_async(&mut redis).await.unwrap();
}

pub struct Run<'a> {
    versions: &'a Versions,
    turns: std::collections::VecDeque<Version>,
    database: Database,
    redis_commands: RedisCommands,
    labels: Labels,
    pub record: Vec<String>,
    /// The PKCE verifier of the last login.
    pub verifier: String,
}

/// The answer to a request, as it is.
pub struct Answer {
    pub status: u16,
    pub location: String,
    pub body: String,
}

impl Answer {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or_else(|e| panic!("{e}: {}", self.body))
    }

    /// A field of the JSON body.
    pub fn field(&self, name: &str) -> String {
        let json = self.json();
        let value = json[name].as_str();
        value
            .unwrap_or_else(|| panic!("{name}: {json}"))
            .to_string()
    }
}

pub const FORM: &str = "application/x-www-form-urlencoded";

impl Run<'_> {
    pub async fn get(&mut self, name: &str, target: &str) -> Answer {
        self.send(name, reqwest::Method::GET, target, &[], "").await
    }

    pub async fn post(&mut self, name: &str, target: &str, params: &[(&str, &str)]) -> Answer {
        let body = form(params);
        let headers = [("content-type", FORM)];
        self.send(name, reqwest::Method::POST, target, &headers, &body)
            .await
    }

    pub async fn send(
        &mut self,
        name: &str,
        method: reqwest::Method,
        target: &str,
        headers: &[(&str, &str)],
        body: &str,
    ) -> Answer {
        let version = self.turns.pop_front().unwrap();
        let address = self.versions.address(version);
        let answer = request(address, method, target, headers, body).await;
        let (answer, headers) = answer;
        let text = format!("{} {headers}\n{}", answer.status, answer.body);
        self.write_down(name, &text).await;
        answer
    }

    /// Calls a function, see `go_calls_test`.
    pub async fn call(&mut self, function: &str, arguments: &[&str]) -> Value {
        let version = self.turns.pop_front().unwrap();
        let arguments: Vec<String> = arguments.iter().map(ToString::to_string).collect();
        let answer = match version {
            Go => {
                let call = json!({ "function": function, "arguments": arguments }).to_string();
                let address = self.versions.address(Go);
                let method = reqwest::Method::POST;
                let (answer, _) = request(address, method, "/rust/call", &[], &call).await;
                match answer.status {
                    500 => json!("panic"),
                    _ => answer.json(),
                }
            }
            Rust => {
                let provider = self.versions.provider.clone();
                let name = function.to_string();
                let called =
                    tokio::spawn(async move { call(&provider, &name, &arguments).await }).await;
                called.unwrap_or(json!("panic"))
            }
        };
        if let Some(secret) = answer["result"].as_str().filter(|_| function == LOGIN) {
            self.labels.add("secret", secret);
        }
        self.write_down(function, &answer.to_string()).await;
        answer
    }

    async fn write_down(&mut self, name: &str, answer: &str) {
        let redis = self.redis_commands.take().await;
        let mongo = take_profile(&self.database, 2).await;
        let text = format!(
            "{name}\n{answer}\n{}\n{}",
            redis.join("\n"),
            mongo.join("\n")
        );
        self.record.push(self.labels.replace_in(&text));
    }

    /// Changes something behind the back of the versions.
    pub async fn redis(&mut self, command: &[&str]) -> redis::Value {
        let mut redis = redis_connection().await;
        let mut cmd = redis::cmd(command[0]);
        let answer = cmd.arg(&command[1..]).query_async(&mut redis).await;
        self.redis_commands.take().await;
        answer.unwrap()
    }

    pub async fn redis_text(&mut self, key: &str) -> String {
        redis::from_redis_value(self.redis(&["GET", key]).await).unwrap()
    }
}

/// `schema.SetAuthRequestIsAuth`, whose result is a secret.
pub const LOGIN: &str = "SetAuthRequestIsAuth";

pub fn form(params: &[(&str, &str)]) -> String {
    let encode = crate::gocompat::query::query_escape;
    let pairs = params.iter();
    let pairs: Vec<String> = pairs
        .map(|(k, v)| format!("{}={}", encode(k), encode(v)))
        .collect();
    pairs.join("&")
}

/// The answer, and its headers as sorted text.
pub async fn request(
    address: &str,
    method: reqwest::Method,
    target: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> (Answer, String) {
    static CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
        let builder = reqwest::Client::builder().no_proxy().no_gzip();
        builder
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap()
    });
    let mut request = CLIENT.request(method, format!("http://{address}{target}"));
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let response = request.body(body.to_string()).send().await.unwrap();
    let status = response.status().as_u16();
    // The server writes these.
    let transport = ["connection", "content-length", "date", "transfer-encoding"];
    let headers = response.headers().clone();
    let mut texts: Vec<String> = headers
        .iter()
        .filter(|(name, _)| !transport.contains(&name.as_str()))
        .map(|(name, value)| format!("{name}: {}", value.to_str().unwrap()))
        .collect();
    texts.sort();
    let location = headers.get("location").map_or("", |l| l.to_str().unwrap());
    let answer = Answer {
        status,
        location: location.to_string(),
        body: response.text().await.unwrap(),
    };
    (answer, texts.join("\n"))
}

/// The commands that Redis gets for the database of this run.
struct RedisCommands {
    lines: mpsc::UnboundedReceiver<String>,
    reader: JoinHandle<()>,
    sent: usize,
}

impl RedisCommands {
    async fn start() -> Self {
        let mut stream = TcpStream::connect(REDIS_ADDRESS).await.unwrap();
        stream.write_all(b"MONITOR\r\n").await.unwrap();
        let mut lines = BufReader::new(stream).lines();
        assert_eq!(lines.next_line().await.unwrap().unwrap(), "+OK");
        let (sender, receiver) = mpsc::unbounded_channel();
        let database = format!(" [{} ", redis_db());
        let reader = tokio::spawn(async move {
            while let Some(line) = lines.next_line().await.unwrap() {
                if line.contains(&database) && sender.send(line).is_err() {
                    break;
                }
            }
        });
        RedisCommands {
            lines: receiver,
            reader,
            sent: 0,
        }
    }

    /// The commands since the last call.
    async fn take(&mut self) -> Vec<String> {
        self.sent += 1;
        let end = format!("end of step {}", self.sent);
        let mut redis = redis_connection().await;
        let () = redis::cmd("ECHO")
            .arg(&end)
            .query_async(&mut redis)
            .await
            .unwrap();
        let mut commands = Vec::new();
        loop {
            let line = self.lines.recv().await.unwrap();
            if line.contains(&end) {
                return commands;
            }
            let (_, command) = line.split_once("] ").unwrap();
            let mut words = command.splitn(2, ' ');
            let name = words.next().unwrap().to_uppercase();
            let opens_a_connection = ["\"SELECT\"", "\"HELLO\"", "\"CLIENT\"", "\"PING\""];
            if !opens_a_connection.contains(&name.as_str()) {
                commands.push(format!("{name} {}", words.next().unwrap_or_default()));
            }
        }
    }
}

impl Drop for RedisCommands {
    fn drop(&mut self) {
        self.reader.abort();
    }
}

/// Gives the values that are new in every run a name that is the same in every run.
#[derive(Default)]
pub struct Labels {
    by_value: HashMap<String, String>,
    counts: HashMap<String, usize>,
    secrets: Vec<(String, String)>,
}

static CHANGING: LazyLock<Regex> = LazyLock::new(|| {
    let patterns = [
        r"(?P<jwe>eyJ[\w-]*\.[\w-]*\.[\w-]+\.[\w-]+\.[\w-]+)",
        r"(?P<jwt>eyJ[\w-]*\.[\w-]+\.[\w-]+)",
        r"(?P<uuid>[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12})",
        r"(?P<sha256>\b[0-9a-f]{64}\b)",
        r"(?P<time>\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d+)?(?:Z|[+-]\d\d:\d\d))",
        r#"(?P<name>\\*"(?:exp|iat|nbf|auth_time)\\*"):(?P<seconds>\d{10})\b"#,
        r#"(?P<hash>"(?:at_hash|c_hash)"):"[\w-]+""#,
        // One second may have passed.
        r#"(?P<validity>"expires_in":|expires_in=)(?:99\d|1000)\b"#,
    ];
    Regex::new(&patterns.join("|")).unwrap()
});

impl Labels {
    pub fn add(&mut self, kind: &str, value: &str) {
        let label = self.label(kind, value);
        self.secrets.push((value.to_string(), label));
    }

    fn label(&mut self, kind: &str, value: &str) -> String {
        if let Some(label) = self.by_value.get(value) {
            return label.clone();
        }
        let count = self.counts.entry(kind.to_string()).or_default();
        *count += 1;
        let label = format!("<{kind} {count}>");
        self.by_value.insert(value.to_string(), label.clone());
        label
    }

    pub fn replace_in(&mut self, text: &str) -> String {
        let mut text = text.to_string();
        for (secret, label) in &self.secrets {
            text = text.replace(secret, label);
        }
        let mut claims = String::new();
        let mut replace = |found: &Captures| {
            let group = |name: &str| found.name(name).map(|value| value.as_str());
            for kind in ["jwe", "uuid", "sha256"] {
                if let Some(value) = group(kind) {
                    return self.label(kind, value);
                }
            }
            if let Some(token) = group("jwt") {
                if !self.by_value.contains_key(token) {
                    claims.push_str(&decode_jwt(token));
                }
                return self.label("jwt", token);
            }
            if let Some(time) = group("time") {
                let parsed = time::parse(time::RFC3339, time, chrono_tz::Tz::UTC).unwrap();
                // Both write as many digits as there are.
                assert!(!(time.contains('.') && time.contains("0Z")), "{time}");
                return relative(time, parsed);
            }
            if let (Some(name), Some(seconds)) = (group("name"), group("seconds")) {
                let time = Time::from_unix(seconds.parse().unwrap(), 0);
                return format!("{name}:{}", relative(seconds, time));
            }
            if let Some(name) = group("hash") {
                return format!("{name}:<hash>");
            }
            let validity = group("validity").unwrap();
            format!("{validity}<almost 1000>")
        };
        let text = CHANGING.replace_all(&text, &mut replace).into_owned();
        if claims.is_empty() {
            return text;
        }
        text + &self.replace_in(&claims)
    }
}

/// The header and the claims, one per line.
fn decode_jwt(token: &str) -> String {
    let parts = token.split('.').take(2);
    let parts = parts.map(|part| Encoding::RawUrl.decode(part.as_bytes()).unwrap());
    parts
        .map(|part| format!("\n{}", String::from_utf8(part).unwrap()))
        .collect()
}

/// The time to the next ten seconds, seen from now. Times that are far away do not change.
fn relative(text: &str, time: Time) -> String {
    let seconds = (time.unix_nano() - Time::now().unix_nano()) as f64 / 1e9;
    if seconds.abs() > 10_000.0 {
        return text.to_string();
    }
    format!("<now {:+}>", (seconds / 10.0).round() as i64 * 10)
}
