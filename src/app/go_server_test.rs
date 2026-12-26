//! Compares when the server answers and closes connections with what `tools/export-fixtures router`
//! has recorded: too slow clients, clients that close their sending side, HTTP/2 and the shutdown.

use std::time::Duration;

use axum::extract::Request;
use axum::http::StatusCode;
use serde::Deserialize;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::task::{JoinHandle, JoinSet};
use tokio::time::{Instant, Sleep, sleep, sleep_until, timeout, timeout_at};
use tonic::codegen::tokio_stream::StreamExt;

use super::go_router_test::{normal_log, read_answer, remove_unknown_length, set_up_mode};
use super::router::init_gin;
use super::testinit::{AccessLog, Answer, Server};
use crate::gin::server::Timeouts;
use crate::gin::{Engine, MatchedRoute};
use crate::testutil::block_on;
use crate::testutil::fixture::json;

/// All times of a session are multiples of it.
const READ_TIMEOUT: Duration = Duration::from_millis(800);
/// When a session ends that nobody has closed.
const HORIZON: f64 = 3.5;
/// The recorded times are rounded to the quarter.
const TOLERANCE: f64 = 0.22;
/// A session that takes longer is stuck.
const PATIENCE: Duration = Duration::from_secs(30);

#[derive(Deserialize)]
struct Recorded {
    answers: Vec<Answer>,
    sessions: Vec<Session>,
}

#[derive(Deserialize)]
struct Session {
    name: String,
    actions: Vec<Action>,
    arrivals: Vec<Arrival>,
    closed_at: f64,
    stopped_at: f64,
    log: String,
}

#[derive(Deserialize)]
struct Action {
    at: f64,
    #[serde(default)]
    sends: String,
    #[serde(default)]
    ends: bool,
    #[serde(default)]
    stops: bool,
}

#[derive(Deserialize)]
struct Arrival {
    at: f64,
    answer: usize,
    closes: bool,
}

/// What happens in a session, with the times in multiples of [`READ_TIMEOUT`].
#[derive(Debug, Clone)]
struct Course {
    arrivals: Vec<(f64, Answer, bool)>,
    /// 0 if the connection is still open in the end.
    closed_at: f64,
    stopped_at: f64,
    log: String,
}

/// The differences that `docs/differences.md` describes.
fn apply_differences(session: &str, course: &mut Course, not_found: &Course) {
    let refuse_login = |course: &mut Course, reason: &str| {
        let (_, answer, _) = &mut course.arrivals[0];
        assert_eq!(answer.status, 401);
        answer.status = 400;
        answer.body = answer.body.replace("login failed", reason);
        let length = answer.headers.iter_mut();
        let length = length.filter(|(name, _)| name == "content-length").last();
        length.unwrap().1 = answer.body.len().to_string();
        course.log = course.log.replacen("401", "400", 1);
    };
    match session {
        "preface of another version"
        | "preface with another target"
        | "HTTP/2.0 with another method" => {
            let (_, answer, _) = &mut course.arrivals[0];
            assert_eq!(answer.status, 505);
            answer.status = 400;
            answer.headers.clear();
            answer.body.clear();
        }
        "sending side ends in the head"
        | "four bytes of the next request"
        | "four bytes in two parts" => {
            let (_, answer, _) = course.arrivals.pop().unwrap();
            assert_eq!(answer.body, "400 Bad Request");
        }
        "sending side ends in a body" | "sending side ends in a body before it is read" => {
            course.arrivals[0].2 = true;
        }
        "sending side ends in the body of a login" => {
            refuse_login(course, "unexpected EOF");
        }
        "login without its body" => refuse_login(course, "i/o timeout"),
        "stop without a request" => {
            (course.closed_at, course.stopped_at) = (0.25, 0.25);
        }
        "stop in the head" => {
            let (_, answer, _) = not_found.arrivals[0].clone();
            course.arrivals.push((0.5, answer, true));
            course.log = not_found.log.clone();
        }
        _ => {}
    }
}

impl Course {
    fn is_like(&self, other: &Course) -> bool {
        let is_near = |a: f64, b: f64| (a - b).abs() <= TOLERANCE;
        self.arrivals.len() == other.arrivals.len()
            && self
                .arrivals
                .iter()
                .zip(&other.arrivals)
                .all(|(a, b)| is_near(a.0, b.0) && (&a.1, a.2) == (&b.1, b.2))
            && is_near(self.closed_at, other.closed_at)
            && is_near(self.stopped_at, other.stopped_at)
            && self.log == other.log
    }
}

fn add_test_routes(engine: &mut Engine) {
    fn wait(request: &Request) -> Sleep {
        let route = request.extensions().get::<MatchedRoute>().unwrap();
        let hundredths: u32 = route.params[0].1.parse().unwrap();
        sleep(READ_TIMEOUT * hundredths / 100)
    }
    engine.get("/test/wait/:hundredths", async |request: Request| {
        wait(&request).await;
        "waited"
    });
    engine.post("/test/read/:hundredths", async |request: Request| {
        wait(&request).await;
        let mut body = request.into_body().into_data_stream();
        let mut text = String::new();
        while let Some(chunk) = body.next().await {
            let Ok(chunk) = chunk else {
                return (StatusCode::BAD_REQUEST, format!("broken after {text}"));
            };
            text.push_str(std::str::from_utf8(&chunk).unwrap());
        }
        (StatusCode::OK, format!("read {text}"))
    });
    engine.get("/test/large", async || "0123456789abcdef".repeat(1 << 20));
}

async fn run(session: &Session, server: Server, stopped: JoinHandle<()>) -> Course {
    let begin = Instant::now();
    let at = |time: f64| begin + READ_TIMEOUT.mul_f64(time);
    let now = || begin.elapsed().as_secs_f64() / READ_TIMEOUT.as_secs_f64();

    let stream = TcpStream::connect(&server.address).await.unwrap();
    let (reader, mut writer) = stream.into_split();
    let act = async {
        for action in &session.actions {
            sleep_until(at(action.at)).await;
            if action.ends {
                let _ = writer.shutdown().await;
            } else if action.stops {
                server.stop();
            } else {
                // The server may have closed the connection.
                let _ = writer.write_all(action.sends.as_bytes()).await;
            }
        }
        writer
    };
    let read = async {
        let mut reader = BufReader::new(reader);
        let mut arrivals = Vec::new();
        loop {
            match timeout_at(at(HORIZON), reader.fill_buf()).await {
                Err(_) => return (arrivals, 0.0),
                Ok(Ok(bytes)) if !bytes.is_empty() => {}
                Ok(_) => return (arrivals, now()),
            }
            let arrived_at = now();
            let (answer, closes) = read_answer(&mut reader, "GET").await.unwrap();
            arrivals.push((arrived_at, answer, closes));
        }
    };
    let stop = async {
        let is_stopped = session.actions.iter().any(|action| action.stops);
        if !is_stopped {
            return 0.0;
        }
        stopped.await.unwrap();
        now()
    };
    let (_writer, (arrivals, closed_at), stopped_at) = tokio::join!(act, read, stop);
    Course {
        arrivals,
        closed_at,
        stopped_at,
        log: String::new(),
    }
}

#[test]
fn connections_are_answered_and_closed_when_go_does_it() {
    let Recorded { answers, sessions } = json("router/server.json");
    let _mode = set_up_mode("core");
    assert_eq!(sessions.len(), 56);

    let mut running = JoinSet::new();
    for session in sessions {
        let log = AccessLog::default();
        let mut engine = init_gin().unwrap();
        engine.log_to(log.output());
        add_test_routes(&mut engine);
        let timeouts = Timeouts {
            read: READ_TIMEOUT,
            shutdown: READ_TIMEOUT.mul_f64(HORIZON),
        };
        let (server, stopped) = Server::start_with(engine, timeouts);
        let session = async move {
            let course = timeout(PATIENCE, run(&session, server, stopped)).await;
            let mut course = course.unwrap_or_else(|_| panic!("stuck: {}", session.name));
            course.log = normal_log(&log.take());
            (session, course)
        };
        block_on(async { running.spawn(session) });
    }

    let recorded = |session: &Session| {
        let arrivals = session.arrivals.iter();
        let arrivals = arrivals.map(|each| (each.at, answers[each.answer].clone(), each.closes));
        Course {
            arrivals: arrivals.collect(),
            closed_at: session.closed_at,
            stopped_at: session.stopped_at,
            log: session.log.clone(),
        }
    };
    let courses = block_on(running.join_all());
    let mut names = courses.iter().map(|(session, _)| session);
    let not_found = names.find(|session| session.name == "idle after an answer");
    let not_found = recorded(not_found.unwrap());

    let mut differences = Vec::new();
    for (session, mut got) in courses {
        let mut expected = recorded(&session);
        apply_differences(&session.name, &mut expected, &not_found);
        for (got, expected) in got.arrivals.iter_mut().zip(&mut expected.arrivals) {
            remove_unknown_length(&mut got.1, &expected.1);
        }
        if !got.is_like(&expected) {
            differences.push(format!(
                "{}\n  got  {got:?}\n  want {expected:?}",
                session.name
            ));
        }
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}
