//! Sends the requests of `tools/api/writes_test.go` to the handlers that write articles, comments
//! and ranks, and compares the answers, the requests to go-pttbbs, the locks and what is stored with
//! what `tools/export-fixtures api` has recorded.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use axum::Extension;
use axum::http::{Method, StatusCode};
use axum::routing::{MethodRouter, get, post};
use base64::Engine;
use base64::prelude::{BASE64_STANDARD, BASE64_URL_SAFE_NO_PAD};
use mongodb::Database;
use mongodb::bson::{Bson, Document, RawDocumentBuf, doc};
use redis::Commands;
use regex::{Captures, Regex};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::testinit::{TestRequest, log_in, use_provider};
use super::*;
use crate::gin::MatchedRoute;
use crate::testutil::block_on;
use crate::testutil::fixture;
use crate::testutil::http_server::{Answer, HttpServer, ReceivedRequest};
use crate::testutil::{mongo_database, redis_db};
use crate::types::{
    EXPIRE_HTTP_REQUEST_TS, GO_PTTBBS_PREFIX, IS_OVER_18_NAME, IS_OVER_18_VALUE, PRODUCTION,
    SERVICE_MODE, now_nano_ts,
};
use crate::{db, queue, schema, types};

const LOCKS: &str = "lock:*";
const SOMEBODY: &str = "somebody";

#[derive(Deserialize)]
struct Scenario {
    name: String,
    steps: Vec<Step>,
}

#[derive(Deserialize)]
struct Step {
    wrapper: String,
    target: String,
    body: String,
    user: String,
    setup: Vec<Document>,
    lock: String,
    answers: Vec<StepAnswer>,

    #[serde(flatten)]
    outcome: Outcome,
}

/// The status is 0 when the handler panics.
#[derive(Debug, PartialEq, Deserialize)]
struct Outcome {
    status: u16,
    response_body: String,
    requests: Vec<Request>,
    locks: Vec<String>,
    stored: BTreeMap<String, Change>,
}

#[derive(Debug, PartialEq, Deserialize)]
struct Request {
    text: String,
    locks: Vec<String>,
}

#[derive(Debug, PartialEq, Deserialize)]
struct Change {
    number: usize,
    changed: Vec<Value>,
}

#[derive(Clone, Deserialize)]
struct StepAnswer {
    status: u16,
    body: String,
    is_late: bool,
    takes_locks: bool,
}

fn route(wrapper: &str) -> (&'static str, MethodRouter) {
    match wrapper {
        "CreateArticle" => (CREATE_ARTICLE_R, post(create_article_wrapper)),
        "EditArticle" => (EDIT_ARTICLE_R, post(edit_article_detail_wrapper)),
        "CrossPost" => (CROSS_POST_R, post(cross_post_wrapper)),
        "DeleteArticles" => (DELETE_ARTICLES_R, post(delete_articles_wrapper)),
        "CreateComment" => (CREATE_COMMENT_R, post(create_comment_wrapper)),
        "ReplyComments" => (REPLY_COMMENTS_R, post(reply_comments_wrapper)),
        "DeleteComments" => (DELETE_COMMENTS_R, post(delete_comments_wrapper)),
        "CreateRank" => (CREATE_RANK_R, post(create_rank_wrapper)),
        "GetArticleDetail" => (GET_ARTICLE_R, get(get_article_detail_wrapper)),
        "GetArticleBlocks" => (GET_ARTICLE_BLOCKS_R, get(get_article_blocks_wrapper)),
        "cron" => ("/cron/:bid/:aid", get(read_as_cron)),
        _ => panic!("{wrapper}"),
    }
}

/// Reads an article in the way of the cron jobs.
async fn read_as_cron(Extension(route): Extension<MatchedRoute>) -> (StatusCode, String) {
    let [(_, board_id), (_, article_id)] = &route.params[..] else {
        panic!("{route:?}");
    };
    let user_id = "SYSOP".into();
    let (board_id, article_id) = (board_id.as_str().into(), article_id.as_str().into());
    let c = Context::default();
    let got =
        try_get_article_content_info(&user_id, &board_id, &article_id, &c, true, false, false);
    match got.await {
        Ok(got) => {
            let (md5, create_time) = (
                got.info.content_md5,
                got.article_detail_summary.create_time.0,
            );
            let text = format!("{md5} {create_time} {} {}", got.file_size, got.hash.0);
            (StatusCode::OK, text)
        }
        Err(e) => panic!("{e:?}"),
    }
}

/// `rustWriteTimes`
struct Times {
    start: u64,
    names: HashMap<u64, String>,
}

static TIME_PATTERN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[A-Za-z0-9_-]{11}:|[0-9]+").unwrap());

impl Times {
    fn name(&mut self, nano_ts: u64) -> Option<String> {
        if !(self.start..=now_nano_ts().0 as u64).contains(&nano_ts) {
            return None;
        }
        let number = self.names.len();
        let name = self.names.entry(nano_ts);
        Some(name.or_insert(format!("{{time {number}}}")).clone())
    }

    fn replacement(&mut self, found: &str) -> Option<String> {
        if let Some(id) = found.strip_suffix(':') {
            let nano_ts = BASE64_URL_SAFE_NO_PAD.decode(id).ok()?;
            let nano_ts = u64::from_be_bytes(nano_ts.try_into().ok()?);
            return self.name(nano_ts).map(|name| name + ":");
        }
        let number: u64 = found.parse().ok()?;
        let seconds = self.start / 1_000_000_000..=now_nano_ts().0 as u64 / 1_000_000_000;
        if found.len() == 10 && seconds.contains(&number) {
            return Some("{seconds}".to_string());
        }
        self.name(number)
    }

    fn replace(&mut self, text: &str) -> String {
        let replaced = TIME_PATTERN.replace_all(text, |found: &Captures<'_>| {
            let replacement = self.replacement(&found[0]);
            replacement.unwrap_or_else(|| found[0].to_string())
        });
        replaced.into_owned()
    }

    fn replace_in(&mut self, value: Value) -> Value {
        match value {
            Value::String(text) => Value::String(self.replace(&text)),
            Value::Array(values) => values
                .into_iter()
                .map(|value| self.replace_in(value))
                .collect(),
            Value::Object(fields) => {
                let fields: BTreeMap<String, Value> = fields.into_iter().collect();
                let fields = fields.into_iter();
                let fields = fields.map(|(key, value)| (key, self.replace_in(value)));
                Value::Object(fields.collect::<Map<_, _>>())
            }
            value => value,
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

/// Go-pttbbs looks at the locks while it answers, outside of any future.
fn blocking_redis() -> redis::Connection {
    let address = format!("redis://127.0.0.1:6379/{}", redis_db());
    let client = redis::Client::open(address).unwrap();
    client.get_connection().unwrap()
}

/// The locks have the name of who holds them, unless that is a handler.
fn locks(redis: &mut redis::Connection, is_with_seconds: bool) -> Vec<String> {
    let mut keys: Vec<String> = redis.keys(LOCKS).unwrap();
    keys.sort();
    let lock = |key: String| {
        let value: Option<String> = redis.get(&key).unwrap();
        let mut lock = key.clone();
        if value.as_deref() == Some(SOMEBODY) {
            lock += " of somebody";
        }
        if is_with_seconds {
            let ttl: i64 = redis.pttl(&key).unwrap();
            lock += &format!(" {}", (ttl + 999) / 1000);
        }
        lock
    };
    keys.into_iter().map(lock).collect()
}

fn give_lock(redis: &mut redis::Connection, key: &str) {
    let _: () = redis.set_ex(key, SOMEBODY, 100).unwrap();
}

/// `rustWriteRecorder`: go-pttbbs with the answers of a step.
struct Upstream {
    redis: redis::Connection,
    answers: Vec<StepAnswer>,
    /// The locks during each request.
    locks: Vec<Vec<String>>,
}

impl Upstream {
    fn answer(&mut self, request: &ReceivedRequest) -> Answer {
        self.locks.push(locks(&mut self.redis, true));
        if self.answers.is_empty() {
            return Answer::new(599, "");
        }
        let answer = self.answers.remove(0);
        if answer.takes_locks {
            let keys: Vec<String> = self.redis.keys(LOCKS).unwrap();
            for key in keys {
                give_lock(&mut self.redis, &key);
            }
        }
        let params: Value = serde_json::from_str(&request.body).unwrap_or_default();
        let lines = params["content"].as_array().into_iter().flatten();
        let lines = lines.map(|line| BASE64_STANDARD.decode(line.as_str().unwrap_or_default()));
        let lines: Vec<_> = lines.map(Result::unwrap_or_default).collect();
        let written = BASE64_STANDARD.encode(lines.join(&b'\n'));
        let mut response = Answer::new(answer.status, &answer.body.replace("{written}", &written));
        if answer.is_late {
            response.delay = Duration::from_millis(1200);
        }
        response
    }
}

struct Replay {
    mongo: Database,
    redis: redis::Connection,
    upstream: Arc<Mutex<Upstream>>,
    server: HttpServer,
    collections: BTreeMap<String, Vec<Document>>,
    times: Times,
    /// The documents of each collection after the last step.
    before: HashMap<String, HashSet<Vec<u8>>>,
}

impl Replay {
    async fn run_command(&self, command: Document) {
        self.mongo.run_command(command).await.unwrap();
    }

    /// Also lets MongoDB take every document again.
    async fn empty(&mut self) {
        for name in self.collections.keys() {
            let command = doc! { "collMod": name, "validator": {} };
            self.run_command(command).await;
            let collection = self.mongo.collection::<Document>(name);
            collection.delete_many(doc! {}).await.unwrap();
        }
        let _: () = redis::cmd("FLUSHDB").query(&mut self.redis).unwrap();
    }

    async fn start(&mut self) {
        self.empty().await;
        for (name, documents) in &self.collections {
            if !documents.is_empty() {
                let collection = self.mongo.collection::<Document>(name);
                let inserted = collection.insert_many(documents).await.unwrap();
                assert_eq!(inserted.inserted_ids.len(), documents.len());
            }
        }
        self.times = Times {
            start: now_nano_ts().0 as u64,
            names: HashMap::new(),
        };
        self.before.clear();
    }

    async fn changes(&mut self) -> BTreeMap<String, Change> {
        let mut changes = BTreeMap::new();
        for name in self.collections.keys() {
            let collection = self.mongo.collection::<RawDocumentBuf>(name);
            let find = collection.find(doc! {}).projection(doc! { "_id": 0 });
            let mut cursor = find.sort(doc! { "$natural": 1 }).await.unwrap();
            let before = self.before.remove(name).unwrap_or_default();
            let mut stored = HashSet::new();
            let mut changed = Vec::new();
            while cursor.advance().await.unwrap() {
                let raw = cursor.current().as_bytes().to_vec();
                if !before.contains(&raw) {
                    let document: Document = cursor.current().try_into().unwrap();
                    let value = extended_json(&Bson::Document(document));
                    changed.push(self.times.replace_in(value));
                }
                assert!(stored.insert(raw), "two documents are the same");
            }
            let number = stored.len();
            if !changed.is_empty() || number != before.len() {
                changes.insert(name.clone(), Change { number, changed });
            }
            self.before.insert(name.clone(), stored);
        }
        changes
    }

    async fn serve(&mut self, step: &Step) -> (u16, String, String) {
        let (route, handler) = route(&step.wrapper);
        let cookie = format!("{}={}", IS_OVER_18_NAME.get(), IS_OVER_18_VALUE.get());
        let method = match step.wrapper.starts_with("Get") || step.wrapper == "cron" {
            true => Method::GET,
            false => Method::POST,
        };
        let request = TestRequest::new(method, &step.target).body(step.body.clone());
        let mut request = request.header("Cookie", &cookie);
        let mut token = String::new();
        if !step.user.is_empty() {
            token = log_in(&step.user).await;
            request = request.user(&token);
        }
        match tokio::spawn(request.send(route, handler)).await {
            Ok(response) => (response.status.as_u16(), response.body, token),
            Err(e) => {
                assert!(e.is_panic(), "{e}");
                (0, String::new(), token)
            }
        }
    }

    async fn replay(&mut self, step: &Step) -> Outcome {
        for command in &step.setup {
            self.run_command(command.clone()).await;
        }
        if !step.setup.is_empty() || self.before.is_empty() {
            self.changes().await;
        }
        let keys: Vec<String> = self.redis.keys(LOCKS).unwrap();
        for key in keys {
            let _: () = self.redis.del(key).unwrap();
        }
        if !step.lock.is_empty() {
            give_lock(&mut self.redis, &step.lock);
        }
        {
            let mut upstream = self.upstream.lock().unwrap();
            upstream.answers = step.answers.clone();
            upstream.locks.clear();
        }
        let is_late = step.answers.iter().any(|each| each.is_late);
        EXPIRE_HTTP_REQUEST_TS.set(if is_late { 1 } else { 10 });

        let (status, response_body, token) = self.serve(step).await;
        // The comments that a reader has queued are stored now.
        queue::close().await;
        queue::start().unwrap();
        let locks_during = std::mem::take(&mut self.upstream.lock().unwrap().locks);
        let received = self.server.received();
        assert_eq!(received.len(), locks_during.len());
        let requests = received.iter().zip(locks_during).map(|(request, locks)| {
            let text = self.times.replace(&text_of(request, &token));
            Request { text, locks }
        });
        Outcome {
            status,
            requests: requests.collect(),
            response_body: self.times.replace(&response_body),
            locks: locks(&mut self.redis, false),
            stored: self.changes().await,
        }
    }
}

fn text_of(request: &ReceivedRequest, token: &str) -> String {
    let mut authorization = request.header("authorization").to_string();
    if !token.is_empty() {
        authorization = authorization.replace(token, "{token}");
    }
    [
        &*request.method,
        &request.target,
        &request.body,
        &authorization,
        request.header("x-forwarded-for"),
    ]
    .join(" ")
}

/// Only the parts that are not the same.
fn difference(got: &Outcome, want: &Outcome) -> Vec<String> {
    let mut parts = Vec::new();
    let mut compare = |name: &str, got: String, want: String| {
        if got != want {
            parts.push(format!("  {name}\n    got  {got}\n    want {want}"));
        }
    };
    let answer = |outcome: &Outcome| format!("{} {}", outcome.status, outcome.response_body);
    compare("answer", answer(got), answer(want));
    compare(
        "requests",
        format!("{:?}", got.requests),
        format!("{:?}", want.requests),
    );
    compare(
        "locks",
        format!("{:?}", got.locks),
        format!("{:?}", want.locks),
    );
    let names: HashSet<_> = got.stored.keys().chain(want.stored.keys()).collect();
    for name in names {
        let text = |outcome: &Outcome| {
            let change = outcome.stored.get(name);
            change.map_or(String::new(), |change| {
                let changed = Value::Array(change.changed.clone());
                format!("{} {changed}", change.number)
            })
        };
        compare(name, text(got), text(want));
    }
    parts
}

#[test]
fn the_handlers_that_write_do_what_go_does() {
    let _types = types::testinit::set_is_test();
    let _db = db::testinit::set_is_test();
    let _schema = schema::testinit::set_is_test();
    let _queue = queue::testinit::set_is_test();
    SERVICE_MODE.set(PRODUCTION.into());
    let _provider = use_provider();
    let scenarios: Vec<Scenario> = fixture::json("api/writes.json");
    let mut stored: Vec<BTreeMap<String, Vec<Document>>> = fixture::json("api/writes_db.json");

    let upstream = Arc::new(Mutex::new(Upstream {
        redis: blocking_redis(),
        answers: Vec::new(),
        locks: Vec::new(),
    }));
    let answering = upstream.clone();
    let server = HttpServer::start(move |request| answering.lock().unwrap().answer(request));
    let prefix = GO_PTTBBS_PREFIX.replace(format!("{}/v1", server.url));
    let expire = EXPIRE_HTTP_REQUEST_TS.get();

    let differences = block_on(async {
        let mut replay = Replay {
            mongo: mongo_database().await,
            redis: blocking_redis(),
            upstream,
            server,
            collections: stored.remove(0),
            times: Times {
                start: 0,
                names: HashMap::new(),
            },
            before: HashMap::new(),
        };
        let mut differences = Vec::new();
        for scenario in &scenarios {
            replay.start().await;
            for (idx, step) in scenario.steps.iter().enumerate() {
                let got = replay.replay(step).await;
                if got != step.outcome {
                    differences.push(format!(
                        "{} {idx} {} {} {} {}\n{}",
                        scenario.name,
                        step.wrapper,
                        step.target,
                        step.user,
                        step.body,
                        difference(&got, &step.outcome).join("\n")
                    ));
                }
            }
        }
        replay.empty().await;
        differences
    });
    GO_PTTBBS_PREFIX.set(prefix);
    EXPIRE_HTTP_REQUEST_TS.set(expire);
    let number = differences.len();
    let shown = differences.iter().take(5).cloned().collect::<Vec<_>>();
    assert!(number == 0, "{number} differ:\n{}", shown.join("\n"));
}
