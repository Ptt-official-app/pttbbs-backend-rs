//! Repeats the requests to the account handlers that `tools/export-fixtures api` has recorded, and
//! compares what they answer, send, store and log.

use std::collections::{BTreeMap, HashMap};
use std::io::Write;
use std::sync::{Arc, LazyLock, Mutex};

use axum::routing::{MethodRouter, get, post};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use mongodb::bson::{Bson, Document, doc};
use redis::AsyncCommands;
use regex::Regex;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

use super::go_wrappers_test::sorted_headers;
use super::testinit::{TestRequest, use_provider};
use super::*;
use crate::gocompat::{Duration, Time};
use crate::oidc::oidc::AuthRequest;
use crate::schema::{OIDCAuthRequest, OIDCRefreshToken, save_auth_request, set_oidc_refresh_token};
use crate::testutil::fixture::json as fixture;
use crate::testutil::http_server::{Answer, HttpServer};
use crate::testutil::{block_on, mongo_database, mongo_dbname, redis_connection, spawn};
use crate::types::{
    EMAIL_SERVER, GO_PTTBBS_PREFIX, PRODUCTION, SERVICE_MODE, STATIC_DIR, WEB_CLIENT_ID,
    now_nano_ts,
};
use crate::{db, schema, types};

#[derive(Deserialize)]
struct Accounts {
    seed: BTreeMap<String, Vec<String>>,
    pages: BTreeMap<String, String>,
    secrets: Vec<String>,
    scenarios: Vec<Scenario>,
}

#[derive(Deserialize)]
struct Scenario {
    name: String,
    steps: Vec<Step>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Step {
    r#do: String,
    args: Vec<String>,

    route: String,
    method: String,
    target: String,
    client_ip: String,
    mode: String,
    headers: Vec<(String, String)>,
    body: String,
    answers: HashMap<String, RecordedAnswer>,
    is_mail_refused: bool,

    #[serde(flatten)]
    outcome: Outcome,
    logged: Vec<String>,
}

#[derive(Deserialize, Clone)]
struct RecordedAnswer {
    status: u16,
    body: String,
}

#[derive(Deserialize, Default, Debug, PartialEq)]
#[serde(default)]
struct Outcome {
    status: u16,
    response_headers: Vec<(String, String)>,
    response_body: String,
    /// What go-pttbbs has received.
    requests: Vec<String>,
    mails: Vec<String>,
    added: Vec<String>,
    removed: Vec<String>,
    login_log: String,
}

/// The route of a handler, as it is written in Go.
fn handler(name: &str) -> Option<(&'static str, MethodRouter)> {
    Some(match name {
        "login" => (LOGIN_R, post(login_wrapper)),
        "attempt login" => (ATTEMPT_LOGIN_R, post(attempt_login_wrapper)),
        "logout" => (LOGOUT_R, post(logout_wrapper)),
        "refresh" => (REFRESH_R, post(refresh_wrapper)),
        "attempt register" => (ATTEMPT_REGISTER_USER_R, post(attempt_register_user_wrapper)),
        "register" => (REGISTER_USER_R, get(register_user_wrapper)),
        "register client" => (REGISTER_CLIENT_R, post(register_client_wrapper)),
        "exists user" => (CHECK_EXISTS_USER_R, post(check_exists_user_wrapper)),
        "change passwd" => (CHANGE_PASSWD_R, post(change_passwd_wrapper)),
        "attempt change email" => (ATTEMPT_CHANGE_EMAIL_R, post(attempt_change_email_wrapper)),
        "change email" => (CHANGE_EMAIL_R, post(change_email_wrapper)),
        "attempt set id email" => (ATTEMPT_SET_ID_EMAIL_R, post(attempt_set_id_email_wrapper)),
        "set id email" => (SET_ID_EMAIL_R, post(set_id_email_wrapper)),
        "my info" => (GET_MY_USER_INFO_R, get(get_my_user_info_wrapper)),
        "info" => (GET_USER_INFO_R, get(get_user_info_wrapper)),
        "user id" => (GET_USER_ID_R, get(get_user_id_wrapper)),
        "user id all guest" => (GET_USER_ID_R, get(get_user_id_all_guest_wrapper)),
        "username" => (GET_USERNAME_R, get(get_username_wrapper)),
        "visit count" => (GET_USER_VISIT_COUNT_R, get(get_user_visit_count_wrapper)),

        "page index" => (INDEX_HTML_R, get(index_html_wrapper)),
        "page root" => (ROOT_HTML_R, get(index_html_wrapper)),
        "page class boards" => (CLS_BOARDS_HTML_R, get(all_html_wrapper)),
        "page boards" => (BOARDS_HTML_R, get(all_html_wrapper)),
        "page popular boards" => (BOARDS_POPULAR_HTML_R, get(all_html_wrapper)),
        "page favorites" => (BOARDS_FAVORITES_HTML_R, get(all_html_wrapper)),
        "page articles" => (ARTICLES_HTML_R, get(all_html_wrapper)),
        "page article" => (ARTICLE_HTML_R, get(all_html_wrapper)),
        "page create article" => (CREATE_ARTICLE_HTML_R, get(all_html_wrapper)),
        "page login" => (LOGIN_HTML_R, get(login_html_wrapper)),
        "page register" => (REGISTER_HTML_R, get(register_html_wrapper)),
        "page init" => (INIT_HTML_R, get(init_html_wrapper)),
        "page error" => (ERR_HTML_R, get(error_html_wrapper)),
        "page user" => (USER_HTML_R, get(user_html_wrapper)),
        "page change passwd" => (
            USER_CHANGE_PASSWD_HTML_R,
            get(user_change_passwd_html_wrapper),
        ),
        "page attempt change email" => (
            USER_ATTEMPT_CHANGE_EMAIL_HTML_R,
            get(user_attempt_change_email_html_wrapper),
        ),
        "page change email" => (
            USER_CHANGE_EMAIL_HTML_R,
            get(user_change_email_html_wrapper),
        ),
        "page attempt set id email" => (
            USER_ATTEMPT_SET_ID_EMAIL_HTML_R,
            get(user_attempt_set_id_email_html_wrapper),
        ),
        "page set id email" => (
            USER_SET_ID_EMAIL_HTML_R,
            get(user_set_id_email_html_wrapper),
        ),
        _ => return None,
    })
}

/// `rustNames`: gives names to what is different in each run.
#[derive(Default)]
struct Names {
    values: BTreeMap<String, String>,
    counts: HashMap<&'static str, usize>,
}

static NAMED_TEXTS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?-u)eyJ[\w-]+\.[\w-]+\.[\w-]+|friend\.[\w-]+|\d{4}-\d\d-\d\d(?:T[\d:.]+(?:Z|[+-]\d\d:\d\d)| [\d:.]+ \+0800 CST)|[\w-]+",
    )
    .unwrap()
});
static UUID: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$").unwrap()
});
static TIME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u)\d{4}-\d\d-\d\d[T ][\d:.]{8,}").unwrap());
static LOGIN_CODE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"^2fa:.* \{"token":"([0-9]{6})"\}$"#).unwrap());
static NOW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?-u)^1[7-9]\d{8}(\d{9})?$").unwrap());
static SECONDS_LEFT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?-u)^8639\d$").unwrap());

/// How the tokens start that the pages create. They only differ in the time.
const NEW_CSRF_TOKEN: &str = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJleHAi";

fn kind(text: &str) -> Option<&'static str> {
    if text.starts_with("eyJ") && text.matches('.').count() == 2 {
        return Some("jwt");
    }
    if text.starts_with("friend.") {
        return Some("username");
    }
    if UUID.is_match(text) {
        return Some("uuid");
    }
    if !text.contains(|c: char| c.is_ascii_uppercase() || c.is_ascii_digit()) {
        return None;
    }
    match text.len() {
        22 => Some("id"),
        43 => Some("token"),
        64 => Some("hash"),
        _ => None,
    }
}

impl Names {
    fn add(&mut self, kind: &'static str, text: &str) -> String {
        let count = self.counts.entry(kind).or_default();
        *count += 1;
        let name = format!("{{{kind} {count}}}");
        self.values.insert(text.to_string(), name.clone());
        name
    }

    fn replace(
        &mut self,
        text: &str,
        add: impl Fn(&mut Self, &'static str, &str) -> String,
    ) -> String {
        let replaced = NAMED_TEXTS.replace_all(text, |found: &regex::Captures| {
            let each = &found[0];
            if let Some(name) = self.values.get(each) {
                return name.clone();
            }
            if TIME.is_match(each) {
                let is_zero = each.starts_with("0001");
                return if is_zero { each } else { "{time}" }.to_string();
            }
            if each.starts_with(NEW_CSRF_TOKEN) {
                return "{csrf token}".to_string();
            }
            if NOW.is_match(each) {
                return "{now}".to_string();
            }
            if SECONDS_LEFT.is_match(each) {
                return "86400".to_string();
            }
            match kind(each) {
                Some(kind) => add(self, kind, each),
                None => each.to_string(),
            }
        });
        replaced.into_owned()
    }

    fn hide(&mut self, text: &str) -> String {
        // It is in the errors of MongoDB.
        self.replace(&text.replace(mongo_dbname(), "{db}"), Self::add)
    }

    /// Names the new texts in the order of the lines without them.
    fn hide_lines(&mut self, mut lines: Vec<String>) -> Vec<String> {
        lines.sort_by_cached_key(|line| self.replace(line, |_, kind, _| format!("{{{kind} ?}}")));
        lines.iter().map(|line| self.hide(line)).collect()
    }

    fn expand(&self, text: &str) -> String {
        let values = self.values.iter();
        values.fold(text.to_string(), |text, (value, name)| {
            text.replace(name, value)
        })
    }
}

#[derive(Default)]
struct Mails {
    is_refused: bool,
    received: Vec<String>,
}

/// Accepts every mail, or none. It points `EMAIL_SERVER` at itself.
fn start_mail_server(mails: Arc<Mutex<Mails>>) -> JoinHandle<()> {
    let listener = block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
    EMAIL_SERVER.set(listener.local_addr().unwrap().to_string());
    spawn(async move {
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            receive_mail(stream, &mails).await;
        }
    })
}

async fn receive_mail(stream: TcpStream, mails: &Mutex<Mails>) {
    let mut stream = BufReader::new(stream);
    stream.write_all(b"220 fake\r\n").await.unwrap();
    let mut recipients = Vec::new();
    let mut message: Option<Vec<String>> = None;
    loop {
        let mut line = String::new();
        if stream.read_line(&mut line).await.unwrap() == 0 {
            return;
        }
        let line = line.trim_end();
        let answer = match (&mut message, line) {
            (Some(lines), ".") => {
                let (header, content) =
                    lines.split_at(lines.iter().position(String::is_empty).unwrap());
                let subject = header
                    .iter()
                    .find_map(|line| line.strip_prefix("Subject: "));
                let content = BASE64_STANDARD.decode(content.concat()).unwrap();
                mails.lock().unwrap().received.push(format!(
                    "{} {}\n{}",
                    recipients.join(" "),
                    subject.unwrap(),
                    String::from_utf8(content).unwrap()
                ));
                message = None;
                "250 queued\r\n"
            }
            (Some(lines), line) => {
                lines.push(line.to_string());
                continue;
            }
            (None, "DATA") => {
                message = Some(Vec::new());
                "354 go\r\n"
            }
            (None, "QUIT") => "221 bye\r\n",
            (None, line) if line.starts_with("RCPT") => {
                if mails.lock().unwrap().is_refused {
                    "550 no\r\n"
                } else {
                    recipients.push(line.to_string());
                    "250 ok\r\n"
                }
            }
            _ => "250 ok\r\n",
        };
        stream.write_all(answer.as_bytes()).await.unwrap();
    }
}

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Write for Log {
    fn write(&mut self, text: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend(text);
        Ok(text.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Unlike the state of [`testinit::setup_test`], nothing is a mock, cookies are set and remote
/// addresses are checked. The fields end in this order.
struct ServiceState {
    _schema: schema::testinit::TestState,
    _db: db::testinit::TestState,
    _types: types::testinit::TestState,
}

fn set_up_service() -> ServiceState {
    let types = types::testinit::set_is_test();
    let db = db::testinit::set_is_test();
    SERVICE_MODE.set(PRODUCTION.into());
    ServiceState {
        _schema: schema::testinit::set_is_test(),
        _db: db,
        _types: types,
    }
}

impl Drop for ServiceState {
    fn drop(&mut self) {
        block_on(empty_databases());
        SERVICE_MODE.reset();
        EMAIL_SERVER.reset();
        GO_PTTBBS_PREFIX.reset();
        STATIC_DIR.reset();
    }
}

const COLLECTIONS: [&str; 5] = [
    "user",
    "user_email",
    "user_id_email",
    "client",
    "user_visit",
];

async fn empty_databases() {
    let mongo = mongo_database().await;
    for name in COLLECTIONS {
        let collection = mongo.collection::<Document>(name);
        collection.delete_many(doc! {}).await.unwrap();
    }
    let mut redis = redis_connection().await;
    let _: () = redis::cmd("FLUSHDB").query_async(&mut redis).await.unwrap();
}

async fn store_seed(seed: &BTreeMap<String, Vec<String>>) {
    let mongo = mongo_database().await;
    let now = now_nano_ts().0.to_string();
    for (name, documents) in seed {
        let documents = documents.iter().map(|each| -> Document {
            serde_json::from_str(&each.replace("{now}", &now)).unwrap()
        });
        let collection = mongo.collection::<Document>(name);
        collection.insert_many(documents).await.unwrap();
    }
}

/// Canonical extended JSON, for the types that are stored here.
fn canonical_json(value: &Bson) -> Value {
    match value {
        Bson::Document(document) => {
            let fields = document.iter();
            let fields = fields.map(|(name, value)| (name.clone(), canonical_json(value)));
            Value::Object(fields.collect())
        }
        Bson::Array(values) => values.iter().map(canonical_json).collect(),
        Bson::String(value) => json!(value),
        Bson::Boolean(value) => json!(value),
        Bson::Null => Value::Null,
        Bson::Int32(value) => json!({ "$numberInt": value.to_string() }),
        Bson::Int64(value) => json!({ "$numberLong": value.to_string() }),
        Bson::Binary(value) => json!({ "$binary": {
            "base64": BASE64_STANDARD.encode(&value.bytes),
            "subType": format!("{:02x}", u8::from(value.subtype)),
        }}),
        other => panic!("{other:?}"),
    }
}

/// `RustDocuments` and `RustRedis`
async fn stored_lines() -> Vec<String> {
    let mut lines = Vec::new();
    let mongo = mongo_database().await;
    for name in COLLECTIONS {
        let mut found = mongo
            .collection::<Document>(name)
            .find(doc! {})
            .await
            .unwrap();
        while found.advance().await.unwrap() {
            let mut document = found.deserialize_current().unwrap();
            document.remove("_id");
            let document = canonical_json(&Bson::Document(document));
            lines.push(format!("{name} {document}"));
        }
    }

    let mut redis = redis_connection().await;
    let keys: Vec<String> = redis.keys("*").await.unwrap();
    for key in keys {
        let key_type: String = redis::cmd("TYPE")
            .arg(&key)
            .query_async(&mut redis)
            .await
            .unwrap();
        let values: Vec<String> = if key_type == "set" {
            redis.smembers(&key).await.unwrap()
        } else {
            vec![redis.get(&key).await.unwrap()]
        };
        let seconds: i64 = redis.ttl(&key).await.unwrap();
        // The seconds since it was stored do not count.
        let seconds = (seconds + 15) / 20 * 20;
        for value in values {
            lines.push(format!("{key} {seconds}s {value}"));
        }
    }
    lines
}

/// The lines that the others do not have.
fn without(lines: &[String], others: &[String]) -> Vec<String> {
    let mut others = others.to_vec();
    let mut left = Vec::new();
    for line in lines {
        match others.iter().position(|other| other == line) {
            Some(idx) => drop(others.remove(idx)),
            None => left.push(line.clone()),
        }
    }
    left
}

struct Service {
    names: Names,
    backend: HttpServer,
    answers: Arc<Mutex<HashMap<String, RecordedAnswer>>>,
    mails: Arc<Mutex<Mails>>,
    log: Log,
    state: Vec<String>,
    pages: std::path::PathBuf,
}

impl Service {
    /// Does the steps that are not requests. The result is the body of the response.
    async fn change(&self, step: &Step) -> String {
        let args: Vec<&str> = step.args.iter().map(String::as_str).collect();
        match (&*step.r#do, &*args) {
            ("tokens", [username, client_id]) => {
                let tokens = gen_access_and_refresh_tokens(username, client_id, "").await;
                let tokens = tokens.unwrap();
                return format!("{} {}", tokens.access_token, tokens.refresh_token);
            }
            ("auth request", [id]) => {
                let auth_request = AuthRequest {
                    client_id: WEB_CLIENT_ID.into(),
                    ..Default::default()
                };
                let mut auth_request = OIDCAuthRequest::new(&auth_request, "");
                auth_request.id = id.to_string();
                save_auth_request(&auth_request).await.unwrap();
            }
            ("refresh token", [id, client_id, expiration]) => {
                let is_expired = *expiration == "expired";
                let refresh_token = OIDCRefreshToken {
                    id: id.to_string(),
                    token: id.to_string(),
                    application_id: client_id.to_string(),
                    subject: "SYSOP".into(),
                    expiration: Time::now()
                        + Duration::from_secs(if is_expired { -1 } else { 3600 }),
                    ..Default::default()
                };
                set_oidc_refresh_token(&refresh_token).await.unwrap();
            }
            ("remove page", [name]) => std::fs::remove_file(self.pages.join(name)).unwrap(),
            step => panic!("unknown step: {step:?}"),
        }
        String::new()
    }

    async fn run(&mut self, step: &Step) -> Outcome {
        *self.answers.lock().unwrap() = step.answers.clone();
        self.mails.lock().unwrap().is_refused = step.is_mail_refused;
        self.log.0.lock().unwrap().clear();

        let mut outcome = Outcome::default();
        if let Some((route, handler)) = handler(&step.r#do) {
            assert_eq!(route, step.route);
            SERVICE_MODE.set((&*step.mode).into());
            let target = self.names.expand(&step.target);
            let mut request = TestRequest::new(step.method.parse().unwrap(), &target)
                .body(self.names.expand(&step.body))
                .client_ip(&step.client_ip);
            for (name, value) in &step.headers {
                request = request.header(name, &self.names.expand(value));
            }
            let response = request.send(route, handler).await;
            outcome.status = response.status.as_u16();
            let headers = sorted_headers(&response).into_iter();
            let headers = headers.map(|(name, value)| (name, self.names.hide(&value)));
            outcome.response_headers = headers.collect();
            outcome.response_body = self.names.hide(&response.body);
        } else {
            let body = self.change(step).await;
            outcome.response_body = self.names.hide(&body);
        }

        for request in self.backend.received() {
            let mut text = format!("{} {}", request.method, request.target);
            for name in ["Authorization", "Content-Type", "Cookie", "X-Forwarded-For"] {
                if let Some(value) = request.headers.get(name) {
                    text += &format!("\n{name}: {}", value.to_str().unwrap());
                }
            }
            let text = format!("{text}\n{}", request.body);
            outcome.requests.push(self.names.hide(&text));
        }
        let lines = stored_lines().await;
        for line in &lines {
            if let Some(code) = LOGIN_CODE.captures(line)
                && !self.names.values.contains_key(&code[1])
            {
                self.names.add("code", &code[1]);
            }
        }
        for mail in std::mem::take(&mut self.mails.lock().unwrap().received) {
            outcome.mails.push(self.names.hide(&mail));
        }
        let state = self.names.hide_lines(lines);
        outcome.added = without(&state, &self.state);
        outcome.removed = without(&self.state, &state);
        self.state = state;

        for line in self.log_text().lines() {
            if let Some((_, login)) = line.split_once(": ID: ") {
                outcome.login_log += &self.names.hide(&format!("ID: {}", login.trim_end()));
            }
        }
        outcome
    }

    fn log_text(&self) -> String {
        let log = String::from_utf8(self.log.0.lock().unwrap().clone()).unwrap();
        log.replace("\\x1b", "\x1b")
    }

    /// The names of the secrets in the log.
    fn logged(&self, secrets: &[String]) -> Vec<String> {
        let log = self.log_text();
        // The digits of a time may be those of a code.
        let log = TIME.replace_all(&log, "");
        let named = self.names.values.iter();
        let secrets = secrets.iter().map(|secret| (secret, secret));
        let logged = named
            .chain(secrets)
            .filter(|(value, _)| log.contains(*value));
        logged.map(|(_, name)| name.clone()).collect()
    }
}

#[test]
fn the_account_handlers_are_like_go() {
    let _state = set_up_service();
    let _provider = use_provider();
    let accounts: Accounts = fixture("api/accounts.json");
    assert!(accounts.scenarios.len() > 80);

    let answers = Arc::<Mutex<HashMap<String, RecordedAnswer>>>::default();
    let backend = HttpServer::start({
        let answers = answers.clone();
        move |request| {
            let path = request.target.split('?').next().unwrap();
            let answers = answers.lock().unwrap();
            let answer = answers.get(path);
            answer.map_or(Answer::new(404, r#"{"Msg":"no answer"}"#), |answer| {
                Answer::new(answer.status, &answer.body)
            })
        }
    });
    GO_PTTBBS_PREFIX.set(backend.url.clone());
    let mails = Arc::<Mutex<Mails>>::default();
    let mail_server = start_mail_server(mails.clone());
    let pages = std::env::temp_dir().join(format!("pttbbs-pages-{}", std::process::id()));
    std::fs::create_dir_all(&pages).unwrap();
    STATIC_DIR.set(pages.to_str().unwrap().to_string());

    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_writer(move || writer.clone());
    let mut service = Service {
        names: Names::default(),
        backend,
        answers,
        mails,
        log,
        state: Vec::new(),
        pages: pages.clone(),
    };

    let mut differences = Vec::new();
    // The log is only that of this thread, which is where `block_on` runs the handlers.
    tracing::subscriber::with_default(subscriber.finish(), || {
        block_on(async {
            for scenario in &accounts.scenarios {
                empty_databases().await;
                store_seed(&accounts.seed).await;
                for (name, content) in &accounts.pages {
                    std::fs::write(pages.join(name), content).unwrap();
                }
                service.names = Names::default();
                service.state = service.names.hide_lines(stored_lines().await);
                for (idx, step) in scenario.steps.iter().enumerate() {
                    let got = service.run(step).await;
                    let logged = service.logged(&accounts.secrets);
                    let is_secret = logged.iter().all(|name| step.logged.contains(name));
                    if got != step.outcome || !is_secret {
                        differences.push(format!(
                            "{} {idx}: {} {} {}\n  got  {got:?} {logged:?}\n  want {:?} {:?}",
                            scenario.name,
                            step.r#do,
                            step.target,
                            step.body,
                            step.outcome,
                            step.logged,
                        ));
                        // The next steps may depend on this one.
                        break;
                    }
                }
            }
        })
    });
    mail_server.abort();
    std::fs::remove_dir_all(&pages).unwrap();
    let shown = differences.iter().take(10).cloned().collect::<Vec<_>>();
    let number = differences.len();
    assert!(number == 0, "{number} differ:\n{}", shown.join("\n"));
}
