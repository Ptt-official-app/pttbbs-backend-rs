//! Compares what clients get over one connection, while their requests are not complete yet, with
//! what `tools/export-fixtures router` has recorded.

use std::time::Duration;

use serde::Deserialize;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::time::timeout;

use super::go_router_test::{normal_log, read_answer, remove_unknown_length, set_up_mode};
use super::router::init_gin;
use super::testinit::{AccessLog, Answer, Server};
use crate::testutil::block_on;
use crate::testutil::fixture::json;

/// How long nothing may arrive when the client has to go on first.
const QUIET: Duration = Duration::from_millis(60);
const TIME_LIMIT: Duration = Duration::from_secs(10);

#[derive(Deserialize)]
struct Connections {
    answers: Vec<Answer>,
    conversations: Vec<Conversation>,
}

#[derive(Deserialize)]
struct Conversation {
    name: String,
    steps: Vec<Step>,
}

#[derive(Deserialize)]
struct Step {
    sends: Vec<Text>,
    answers: Vec<usize>,
    closes: Vec<bool>,
    log: String,
}

#[derive(Deserialize)]
struct Text {
    text: String,
    times: usize,
}

/// The end of the connection is an arrival, too.
async fn is_quiet(stream: &mut BufReader<TcpStream>) -> bool {
    timeout(QUIET, stream.fill_buf()).await.is_err()
}

impl Conversation {
    /// How it differs from the recorded one.
    async fn compare(
        &self,
        server: &Server,
        log: &AccessLog,
        answers: &[Answer],
    ) -> Option<String> {
        let mut stream = BufReader::new(TcpStream::connect(&server.address).await.unwrap());
        for (i, step) in self.steps.iter().enumerate() {
            for each in &step.sends {
                let bytes = each.text.repeat(each.times).into_bytes();
                if let Err(e) = stream.write_all(&bytes).await {
                    return Some(format!("step {i}: {e}"));
                }
            }
            // No request of a conversation is a HEAD.
            for (answer, closes) in step.answers.iter().zip(&step.closes) {
                let got = timeout(TIME_LIMIT, read_answer(&mut stream, "GET")).await;
                let Ok(Some(mut got)) = got else {
                    return Some(format!("step {i}: {got:?}"));
                };
                let expected = &answers[*answer];
                remove_unknown_length(&mut got.0, expected);
                if (&got.0, &got.1) != (expected, closes) {
                    return Some(format!("step {i}: {got:?}\n  want {expected:?}, {closes}"));
                }
            }
            if step.closes.last() == Some(&true) {
                let rest = timeout(TIME_LIMIT, stream.fill_buf()).await.unwrap();
                if rest.is_ok_and(|rest| !rest.is_empty()) {
                    return Some(format!("step {i}: the connection did not end"));
                }
            } else if !is_quiet(&mut stream).await {
                return Some(format!("step {i}: too early: {:?}", stream.buffer()));
            }
            let got = normal_log(&log.take());
            if got != step.log {
                return Some(format!("step {i}: {got:?}\n  want {:?}", step.log));
            }
        }
        None
    }
}

#[test]
fn incomplete_requests_are_answered_like_in_go() {
    let recorded: Connections = json("router/connections.json");
    let _mode = set_up_mode("core");
    let log = AccessLog::default();
    let mut engine = init_gin().unwrap();
    engine.log_to(log.output());
    let server = Server::start(engine);

    let mut differences = Vec::new();
    for each in &recorded.conversations {
        log.take();
        let difference = block_on(each.compare(&server, &log, &recorded.answers));
        differences.extend(difference.map(|text| format!("{}: {text}", each.name)));
    }
    assert_eq!(recorded.conversations.len(), 47);
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}
