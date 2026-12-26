//! Repeats the rounds of the jobs that `tools/export-fixtures cron` has recorded, and compares what
//! they send, log and store.

use std::collections::{BTreeMap, HashSet};
use std::ops::RangeInclusive;
use std::pin::Pin;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use axum::Router;
use base64::Engine;
use base64::prelude::{BASE64_STANDARD, BASE64_URL_SAFE_NO_PAD};
use mongodb::Database;
use mongodb::bson::{Bson, Document, RawDocumentBuf, doc};
use redis::AsyncCommands;
use redis::aio::MultiplexedConnection;
use regex::{Captures, Regex};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use tonic::{Code, Request, Response, Status};

use super::testinit::Log;
use super::*;
use crate::gocompat::error::Result;
use crate::mand::man_service_server::{ManService, ManServiceServer};
use crate::mand::{ArticleReply, ArticleRequest, Entry, ListReply, ListRequest, replace_cli};
use crate::testutil::fixture;
use crate::testutil::http_server::{Answer, HttpServer, ReceivedRequest};
use crate::testutil::{block_on, mongo_database, mongo_dbname, redis_connection, spawn};
use crate::types::{
    EXPIRE_HTTP_REQUEST_TS, GO_PTTBBS_PREFIX, LEMMY_PREFIX, PRODUCTION, PTTBBS_LEMMY_PREFIX,
    PTTWEB_BASE_URL, PTTWEB_HOTBOARD_URL, SERVICE_MODE, now_nano_ts,
};
use crate::utils::grpc::GrpcConnection;
use crate::{db, schema, types};

#[derive(Deserialize)]
struct Case {
    name: String,
    setup: Vec<Setup>,
    lock: String,
    job: String,
    answers: Vec<StepAnswer>,
    rest: StepAnswer,

    #[serde(flatten)]
    outcome: Outcome,
}

#[derive(Deserialize)]
struct Setup {
    repeat: usize,
    command: String,
}

#[derive(Clone, Default, Deserialize)]
struct StepAnswer {
    status: u16,
    body: String,
    is_late: bool,
    entries: Option<Vec<StepEntry>>,
}

#[derive(Clone, Deserialize)]
struct StepEntry {
    path: String,
    title: String,
    is_dir: bool,
}

#[derive(Debug, PartialEq, Deserialize)]
struct Outcome {
    error: String,
    n_requests: usize,
    requests: Vec<String>,
    logs: Vec<String>,
    stored: BTreeMap<String, Change>,
    redis: Vec<String>,
}

#[derive(Debug, PartialEq, Deserialize)]
struct Change {
    number: usize,
    n_changed: usize,
    changed: Vec<Value>,
}

const MAX_SHOWN: usize = 20;
/// Longer than any timeout of the client, even on a busy machine.
const LATE: Duration = Duration::from_secs(60);

/// Boxed, because all of them in one future are too large for the stack of a test.
fn run_job(job: &str) -> Pin<Box<dyn Future<Output = Result<()>>>> {
    match job {
        "LoadGeneralBoards" => Box::pin(load_general_boards()),
        "LoadFullClassBoards" => Box::pin(load_full_class_boards()),
        "LoadGeneralArticles" => Box::pin(load_general_articles()),
        "LoadArticleDetails" => Box::pin(load_article_details()),
        "LoadManArticles" => Box::pin(load_man_articles()),
        "LoadManArticleDetails" => Box::pin(load_man_article_details()),
        "LoadPopularBoards" => Box::pin(load_popular_boards()),
        "CalculateUserVisit" => Box::pin(async {
            calculate_user_visit().await;
            Ok(())
        }),
        _ => panic!("{job}"),
    }
}

/// `rustUpstream`
#[derive(Clone, Default)]
struct Upstream(Arc<Mutex<Answers>>);

#[derive(Default)]
struct Answers {
    next: Vec<StepAnswer>,
    rest: StepAnswer,
    requests: Vec<String>,
}

impl Upstream {
    fn next(&self, request: String) -> StepAnswer {
        let mut answers = self.0.lock().unwrap();
        answers.requests.push(request);
        if answers.next.is_empty() {
            return answers.rest.clone();
        }
        answers.next.remove(0)
    }

    fn answer(&self, request: &ReceivedRequest) -> Answer {
        let names = ["content-type", "x-forwarded-for", "authorization", "cookie"];
        let mut parts = vec![&*request.method, &*request.target, &*request.body];
        parts.extend(names.map(|name| request.header(name)));
        let next = self.next(parts.join(" "));
        let mut answer = Answer::new(next.status, &next.body);
        answer.delay = if next.is_late { LATE } else { Duration::ZERO };
        answer
    }

    async fn answer_of_mand<T>(
        &self,
        method: &str,
        fields: &str,
        request: &Request<T>,
    ) -> std::result::Result<StepAnswer, Status> {
        let header = |name| {
            let value = request.metadata().get(name);
            value.map_or("", |value| value.to_str().unwrap())
        };
        let timeout = match header("grpc-timeout") {
            "" => "forever".to_string(),
            timeout => {
                let microseconds: u64 = timeout.strip_suffix('u').unwrap().parse().unwrap();
                format!("{}s", microseconds / 1_000_000)
            }
        };
        let request = [method, fields, &timeout, header("authorization")];
        let answer = self.next(request.join(" "));
        if answer.is_late {
            tokio::time::sleep(LATE).await;
        }
        match answer.status {
            0 => Ok(answer),
            code => Err(Status::new(Code::from_i32(code.into()), answer.body)),
        }
    }
}

#[tonic::async_trait]
impl ManService for Upstream {
    async fn list(
        &self,
        request: Request<ListRequest>,
    ) -> std::result::Result<Response<ListReply>, Status> {
        let ListRequest { board_name, path } = request.get_ref();
        let fields = format!("{board_name:?} {path:?}");
        let answer = self.answer_of_mand("List", &fields, &request).await?;
        let entries = answer.entries.unwrap_or_default().into_iter();
        let entries = entries.map(|each| Entry {
            board_name: board_name.clone(),
            path: each.path,
            title: each.title,
            is_dir: each.is_dir,
        });
        Ok(Response::new(ListReply {
            is_success: true,
            entries: entries.collect(),
        }))
    }

    async fn article(
        &self,
        request: Request<ArticleRequest>,
    ) -> std::result::Result<Response<ArticleReply>, Status> {
        let each = request.get_ref();
        let fields = format!(
            "{:?} {:?} {} {:?} {} {}",
            each.board_name,
            each.path,
            each.select_type,
            each.cache_key,
            each.offset,
            each.max_length
        );
        let answer = self.answer_of_mand("Article", &fields, &request).await?;
        Ok(Response::new(ArticleReply {
            content: answer.body.into_bytes(),
            ..Default::default()
        }))
    }
}

/// `rustTimes`
struct Times {
    clock: RangeInclusive<i64>,
    taken: Vec<i64>,
}

static TIME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[A-Za-z0-9_-]{11}:|[0-9]+").unwrap());
static SETUP_TIME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{now([+-][0-9]+)s\}").unwrap());
static PANIC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\(panic\): .* e: ).*").unwrap());

const SECOND: i64 = 1_000_000_000;

impl Times {
    fn name(&mut self, nano_ts: i64) -> Option<String> {
        if self.clock.contains(&nano_ts) {
            let idx = self.taken.binary_search(&nano_ts).unwrap_or_else(|idx| {
                self.taken.insert(idx, nano_ts);
                idx
            });
            return Some(format!("{{time {idx}}}"));
        }
        let seconds = (nano_ts - self.clock.start()) / SECOND;
        (seconds.abs() < 3600).then(|| format!("{{now{seconds:+}s}}"))
    }

    fn replacement(&mut self, found: &str) -> Option<String> {
        if let Some(id) = found.strip_suffix(':') {
            let nano_ts = BASE64_URL_SAFE_NO_PAD.decode(id).ok()?;
            let nano_ts = i64::from_be_bytes(nano_ts.try_into().ok()?);
            return self.name(nano_ts).map(|name| name + ":");
        }
        self.name(found.parse().ok()?)
    }

    fn replace_in(&mut self, value: &mut Value) {
        match value {
            Value::String(text) => {
                let replaced = TIME.replace_all(text, |found: &Captures<'_>| {
                    let replacement = self.replacement(&found[0]);
                    replacement.unwrap_or_else(|| found[0].to_string())
                });
                *text = replaced.into_owned();
            }
            Value::Array(values) => values.iter_mut().for_each(|value| self.replace_in(value)),
            Value::Object(fields) => {
                fields
                    .iter_mut()
                    .for_each(|(_, value)| self.replace_in(value));
            }
            _ => {}
        }
    }
}

/// The canonical form, which keeps the types.
fn extended_json(value: &Bson) -> Value {
    match value {
        Bson::Document(document) => {
            let fields = document.iter();
            let fields = fields.map(|(key, value)| (key.clone(), extended_json(value)));
            Value::Object(fields.collect())
        }
        Bson::Array(values) => values.iter().map(extended_json).collect(),
        Bson::String(text) => json!(text),
        Bson::Boolean(is_true) => json!(is_true),
        Bson::Null => Value::Null,
        Bson::Int32(number) => json!({ "$numberInt": number.to_string() }),
        Bson::Int64(number) => json!({ "$numberLong": number.to_string() }),
        Bson::Binary(binary) => {
            let base64 = BASE64_STANDARD.encode(&binary.bytes);
            let sub_type = format!("{:02x}", u8::from(binary.subtype));
            json!({ "$binary": { "base64": base64, "subType": sub_type } })
        }
        _ => panic!("{value:?}"),
    }
}

fn last<T: Clone>(items: &[T]) -> Vec<T> {
    items[items.len().saturating_sub(MAX_SHOWN)..].to_vec()
}

type Documents = BTreeMap<String, Vec<RawDocumentBuf>>;

struct Replay {
    mongo: Database,
    redis: MultiplexedConnection,
    upstream: Upstream,
    server_url: String,
    log: Log,
}

impl Replay {
    async fn collections(&self) -> Vec<String> {
        self.mongo.list_collection_names().await.unwrap()
    }

    async fn empty(&mut self) {
        for name in self.collections().await {
            let collection = self.mongo.collection::<Document>(&name);
            collection.delete_many(doc! {}).await.unwrap();
        }
        let flush = redis::cmd("FLUSHDB");
        let _: () = flush.query_async(&mut self.redis).await.unwrap();
    }

    /// Returns the collection that refuses documents from now on.
    async fn set_up(&self, setup: &Setup, now: i64) -> Option<String> {
        let mut command = setup.command.clone();
        if setup.repeat != 0 {
            let (start, document) = command.split_once('[').unwrap();
            let document = document.strip_suffix("]}").unwrap();
            let documents = (1..=setup.repeat).map(|n| document.replace("{n}", &format!("{n:04}")));
            command = format!("{start}[{}]}}", documents.collect::<Vec<_>>().join(","));
        }
        let command = SETUP_TIME.replace_all(&command, |found: &Captures<'_>| {
            let seconds: i64 = found[1].parse().unwrap();
            (now + seconds * SECOND).to_string()
        });
        let command: Document = serde_json::from_str(&command).unwrap();
        let refusing = command.get_str("collMod").ok().map(str::to_string);
        let result = self.mongo.run_command(command).await.unwrap();
        assert!(!result.contains_key("writeErrors"), "{result}");
        refusing
    }

    async fn documents(&self) -> Documents {
        let mut documents = Documents::new();
        for name in self.collections().await {
            let collection = self.mongo.collection::<RawDocumentBuf>(&name);
            let find = collection.find(doc! {}).projection(doc! { "_id": 0 });
            let mut cursor = find.await.unwrap();
            let found = documents.entry(name).or_default();
            while cursor.advance().await.unwrap() {
                found.push(cursor.current().to_owned());
            }
        }
        documents
    }

    async fn changes(&self, before: &Documents, mut times: Times) -> BTreeMap<String, Change> {
        let mut changes = BTreeMap::new();
        for (name, documents) in self.documents().await {
            let before = before.get(&name).map(Vec::as_slice).unwrap_or_default();
            let known: HashSet<_> = before.iter().map(|each| each.as_bytes()).collect();
            let changed = documents
                .iter()
                .filter(|each| !known.contains(each.as_bytes()));
            let changed = changed.map(|each| -> Document { (&**each).try_into().unwrap() });
            let changed: Vec<_> = changed
                .map(|each| extended_json(&Bson::Document(each)))
                .collect();
            if !changed.is_empty() || documents.len() != before.len() {
                changes.insert(name, (documents.len(), changed));
            }
        }
        // Twice, because the numbers are only known after all times were seen.
        for (_, changed) in changes.values() {
            changed
                .iter()
                .cloned()
                .for_each(|mut each| times.replace_in(&mut each));
        }
        let changes = changes.into_iter().map(|(name, (number, mut changed))| {
            changed.iter_mut().for_each(|each| times.replace_in(each));
            changed.sort_by_cached_key(sorted_text);
            let change = Change {
                number,
                n_changed: changed.len(),
                changed: last(&changed),
            };
            (name, change)
        });
        changes.collect()
    }

    /// `RustRedis`
    async fn redis_lines(&mut self) -> Vec<String> {
        let mut keys: Vec<String> = self.redis.keys("*").await.unwrap();
        keys.sort();
        let mut lines = Vec::new();
        for key in keys {
            let value: String = self.redis.get(&key).await.unwrap();
            let seconds: i64 = self.redis.ttl(&key).await.unwrap();
            // The seconds since it was stored do not count.
            let seconds = (seconds + 15) / 20 * 20;
            lines.push(format!("{key} {seconds}s {value}"));
        }
        lines
    }

    /// What the jobs log about their work.
    fn job_logs(&self) -> Vec<String> {
        let mut lines = self.log.take_lines();
        lines.retain(|each| each.starts_with("cron.") || each.starts_with("loadArticleDetails:"));
        lines
    }

    fn hide(&self, text: &str) -> String {
        let text = text.replace(&self.server_url, "{server}");
        text.replace(mongo_dbname(), "{db}")
    }

    async fn run(&mut self, case: &Case) -> Outcome {
        self.empty().await;
        let now = now_nano_ts().0;
        let mut refusing = None;
        for each in &case.setup {
            refusing = self.set_up(each, now).await.or(refusing);
        }
        if !case.lock.is_empty() {
            let _: () = self
                .redis
                .set_ex(&case.lock, "somebody", 100)
                .await
                .unwrap();
        }
        let before = self.documents().await;
        *self.upstream.0.lock().unwrap() = Answers {
            next: case.answers.clone(),
            rest: case.rest.clone(),
            requests: Vec::new(),
        };
        let is_late = case.answers.iter().any(|each| each.is_late);
        EXPIRE_HTTP_REQUEST_TS.set(if is_late { 1 } else { 10 });
        self.log.take_lines();

        // Not in a task, because the log is that of this thread.
        let error = match crate::gocompat::panic::recover(run_job(&case.job)).await {
            Ok(Ok(())) => String::new(),
            Ok(Err(e)) => format!("error: {}", self.hide(&e.to_string())),
            Err(_) => "{panic}".to_string(),
        };

        let times = Times {
            clock: now..=now_nano_ts().0,
            taken: Vec::new(),
        };
        let stored = self.changes(&before, times).await;
        if let Some(name) = refusing {
            let command = doc! { "collMod": name, "validator": {} };
            self.mongo.run_command(command).await.unwrap();
        }
        let logs = last(&self.job_logs()).into_iter();
        let logs = logs.map(|line| PANIC.replace(&self.hide(&line), "$1").into_owned());
        let logs = logs.collect();
        let redis = self.redis_lines().await;
        let answers = self.upstream.0.lock().unwrap();
        Outcome {
            error,
            n_requests: answers.requests.len(),
            requests: last(&answers.requests),
            logs,
            stored,
            redis,
        }
    }
}

/// Go sorts the keys too.
fn sorted_text(value: &Value) -> String {
    serde_json::to_string(value).unwrap()
}

/// The fields end in this order.
struct ServiceState {
    _schema: schema::testinit::TestState,
    _db: db::testinit::TestState,
    _types: types::testinit::TestState,
}

/// Unlike the state of [`super::testinit::setup_test`], nothing is a mock.
fn set_up_service(server_url: &str) -> ServiceState {
    let types = types::testinit::set_is_test();
    let db = db::testinit::set_is_test();
    SERVICE_MODE.set(PRODUCTION.into());
    GO_PTTBBS_PREFIX.set(format!("{server_url}/v1"));
    PTTWEB_HOTBOARD_URL.set(format!("{server_url}/hotboards.html"));
    PTTWEB_BASE_URL.set(format!("{server_url}/web"));
    LEMMY_PREFIX.set(format!("{server_url}/lemmy"));
    PTTBBS_LEMMY_PREFIX.set(format!("{server_url}/pttbbs-lemmy"));
    ServiceState {
        _schema: schema::testinit::set_is_test(),
        _db: db,
        _types: types,
    }
}

impl Drop for ServiceState {
    fn drop(&mut self) {
        SERVICE_MODE.reset();
        EXPIRE_HTTP_REQUEST_TS.reset();
        GO_PTTBBS_PREFIX.reset();
        PTTWEB_HOTBOARD_URL.reset();
        PTTWEB_BASE_URL.reset();
        LEMMY_PREFIX.reset();
        PTTBBS_LEMMY_PREFIX.reset();
    }
}

fn start_mand(upstream: Upstream) -> (String, JoinHandle<()>) {
    let listener = block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let service = ManServiceServer::new(upstream);
    // Not the server of tonic, which also times out after `grpc-timeout` and may be faster than the
    // timeout of the client that is tested here.
    let router = Router::new().route_service("/pttbbs.man.ManService/{method}", service);
    let serve = async { axum::serve(listener, router).await.unwrap() };
    (address, spawn(serve))
}

/// Only the parts that are not the same.
fn difference(got: &Outcome, want: &Outcome) -> Vec<String> {
    let mut parts = Vec::new();
    let mut compare = |name: &str, got: String, want: String| {
        if got != want {
            parts.push(format!("  {name}\n    got  {got}\n    want {want}"));
        }
    };
    compare("error", got.error.clone(), want.error.clone());
    compare(
        "requests",
        format!("{} {:#?}", got.n_requests, got.requests),
        format!("{} {:#?}", want.n_requests, want.requests),
    );
    compare(
        "logs",
        format!("{:#?}", got.logs),
        format!("{:#?}", want.logs),
    );
    compare(
        "redis",
        format!("{:?}", got.redis),
        format!("{:?}", want.redis),
    );
    let names: HashSet<_> = got.stored.keys().chain(want.stored.keys()).collect();
    for name in names {
        let text = |outcome: &Outcome| format!("{:?}", outcome.stored.get(name));
        compare(name, text(got), text(want));
    }
    parts
}

#[test]
fn a_round_of_each_job_is_like_go() {
    let upstream = Upstream::default();
    let server = HttpServer::start({
        let upstream = upstream.clone();
        move |request| upstream.answer(request)
    });
    let (mand_address, mand) = start_mand(upstream.clone());
    let _state = set_up_service(&server.url);
    let connection = block_on(async { GrpcConnection::new(&mand_address) });
    let _cli = replace_cli(Arc::new(connection));

    let log = Log::default();
    let cases: Vec<Case> = fixture::json("cron/cases.json");
    assert!(cases.len() > 150);
    let mut differences = Vec::new();
    log.clone().record(|| {
        block_on(async {
            let mut replay = Replay {
                mongo: mongo_database().await,
                redis: redis_connection().await,
                upstream,
                server_url: server.url.clone(),
                log,
            };
            for case in &cases {
                let got = replay.run(case).await;
                if got != case.outcome {
                    let parts = difference(&got, &case.outcome).join("\n");
                    differences.push(format!("{}\n{parts}", case.name));
                }
            }
            replay.empty().await;
        })
    });
    mand.abort();
    let shown = differences.iter().take(10).cloned().collect::<Vec<_>>();
    let number = differences.len();
    assert!(number == 0, "{number} differ:\n{}", shown.join("\n"));
}
