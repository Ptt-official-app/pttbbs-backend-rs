use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::watch;
use tokio::time::Instant;

use super::graceful::Manager;
use super::log_test::logged;
use super::start::{API_TIMEOUTS, METRICS_TIMEOUTS, run_crons};
use super::testinit::set_up_service;
use crate::gin::server::{Timeouts, listen, serve};
use crate::metrics;

/// The jobs that have started a round after half a minute, in alphabetical order.
fn started_crons(is_all_guest: bool) -> Vec<String> {
    let mut runtime = tokio::runtime::Builder::new_current_thread();
    let runtime = runtime.enable_all().start_paused(true).build().unwrap();
    let log = logged(|| {
        runtime.block_on(async {
            let mut manager = Manager::new();
            run_crons(&mut manager, is_all_guest);
            // The clock moves by itself while everything waits, also for the databases.
            tokio::time::sleep(Duration::from_secs(30)).await;
            tokio::time::resume();
            manager.shut_down(Duration::from_secs(30)).await;
        });
    });
    let names = log.lines().filter_map(|line| {
        let message = line.split_once("msg=\"Retry")?.1;
        let (name, what) = message.split_once(": to ")?;
        (!what.starts_with("sleep")).then(|| name.to_string())
    });
    let mut names: Vec<String> = names.collect();
    names.sort();
    names
}

#[test]
fn the_jobs_depend_on_whether_everybody_is_a_guest() {
    let _service = set_up_service();
    let for_guests = [
        "LoadArticleDetails",
        "LoadGeneralArticles",
        "LoadPopularBoards",
    ];
    assert_eq!(started_crons(true), for_guests);
    assert_eq!(
        started_crons(false),
        [
            "CalculateUserVisit",
            "LoadArticleDetails",
            "LoadGeneralArticles",
            "LoadGeneralBoards",
            "LoadManArticleDetails",
            "LoadManArticles",
            "LoadPopularBoards",
        ]
    );
}

/// How long a client has for its request, on a clock that moves by itself while everything waits.
fn time_for_a_request(timeouts: Timeouts) -> Duration {
    let mut runtime = tokio::runtime::Builder::new_current_thread();
    let runtime = runtime.enable_all().start_paused(true).build().unwrap();
    runtime.block_on(async {
        let listener = listen("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let (_running, shutdown) = watch::channel(false);
        tokio::spawn(serve(listener, metrics::router(), timeouts, shutdown));
        let mut client = TcpStream::connect(address).await.unwrap();
        let start = Instant::now();
        client.write_all(b"GET / HT").await.unwrap();
        assert_eq!(client.read(&mut [0]).await.unwrap(), 0);
        start.elapsed()
    })
}

#[test]
fn a_request_to_the_api_has_180_seconds_to_arrive_and_one_to_the_metrics_10() {
    assert_eq!(time_for_a_request(API_TIMEOUTS).as_secs(), 180);
    assert_eq!(time_for_a_request(METRICS_TIMEOUTS).as_secs(), 10);
}
