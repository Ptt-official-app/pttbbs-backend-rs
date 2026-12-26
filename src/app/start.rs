//! The program `pttbbs-backend`: `main` in `main.go`.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::process::ExitCode;
use std::time::Duration;

use tokio::net::TcpListener;
use tokio::runtime::Runtime;

use super::graceful::Manager;
use super::log::{init_log, log_fatal};
use super::main_init::{exit_with_usage, init_main, parse_ini_flag};
use super::router::init_router;
use super::signals::Signals;
use crate::cron::{
    retry_calculate_user_visit, retry_load_article_details, retry_load_general_articles,
    retry_load_general_boards, retry_load_man_article_details, retry_load_man_articles,
    retry_load_popular_boards,
};
use crate::gin::server::{Timeouts, listen, serve};
use crate::gocompat::error::{Error, Result};
use crate::metrics::{self, METRICS_R, set_build_info};
use crate::queue;
use crate::types::{GIT_VERSION, HTTP_HOST, IS_ALL_GUEST, METRICS_HOST, VERSION};

/// How long the servers wait for their requests before the queue closes.
const HTTP_SHUTDOWN: Duration = Duration::from_secs(5);
pub(super) const API_TIMEOUTS: Timeouts = Timeouts {
    read: Duration::from_secs(180),
    shutdown: HTTP_SHUTDOWN,
};
pub(super) const METRICS_TIMEOUTS: Timeouts = Timeouts {
    read: metrics::READ_TIMEOUT,
    shutdown: HTTP_SHUTDOWN,
};
/// How long everything has to end after a signal.
const SHUTDOWN_LIMIT: Duration = Duration::from_secs(30);

/// The status of a Go program that ends with a panic.
const PANIC: u8 = 2;

/// Answers requests until SIGINT or SIGTERM. `args` are those after the program name.
pub fn pttbbs_backend(args: impl IntoIterator<Item = String>) -> ExitCode {
    init_log();
    let filename = match parse_ini_flag(args) {
        Ok(filename) => filename,
        Err(error) => return exit_with_usage(&error, "pttbbs-backend [-ini <filename>]"),
    };
    let runtime = match Runtime::new() {
        Ok(runtime) => runtime,
        Err(error) => {
            log_fatal(error);
            return ExitCode::FAILURE;
        }
    };
    let result = catch_unwind(AssertUnwindSafe(|| runtime.block_on(run(&filename))));
    // What is left after the shutdown ends with the program, as in Go.
    runtime.shutdown_background();
    match result {
        Ok(Ok(())) => ExitCode::SUCCESS,
        Ok(Err(error)) => {
            log_fatal(error);
            ExitCode::FAILURE
        }
        Err(_) => ExitCode::from(PANIC),
    }
}

async fn run(filename: &str) -> Result<()> {
    let mut signals = Signals::new().map_err(Error::from_display)?;
    let manager = tokio::select! {
        manager = start(filename) => manager?,
        ending = signals.next() => ending.end_program(),
    };
    let requested = signals.shutdown_requested().await;
    requested.map_err(Error::from_display)?;
    tokio::select! {
        () = manager.shut_down(SHUTDOWN_LIMIT) => Ok(()),
        ending = signals.next() => ending.end_program(),
    }
}

/// Starts everything. The jobs of the manager only begin when no step can fail any more.
async fn start(filename: &str) -> Result<Manager> {
    let initialized = init_main(filename).await;
    initialized.map_err(|e| Error::from_display(format!("unable to initMain: e: {e}")))?;
    queue::start()?;
    let router = init_router()?;
    let is_all_guest = IS_ALL_GUEST.get();
    tracing::info!("main: IS_ALL_GUEST: {is_all_guest}");
    let api_listener = listen_or_fail(&HTTP_HOST.get(), "ListenAndServe").await?;
    set_build_info(&VERSION.get(), &GIT_VERSION.get());
    let metrics_listener = match METRICS_HOST.get() {
        host if host.is_empty() => None,
        host => {
            tracing::info!("main: serving metrics: addr: {host} path: {METRICS_R}");
            Some(listen_or_fail(&host, "serve metrics").await?)
        }
    };

    let mut manager = Manager::new();
    run_crons(&mut manager, is_all_guest);
    manager.run(|shutdown| async {
        serve(api_listener, router, API_TIMEOUTS, shutdown).await;
        // Not before, because the requests queue tasks.
        queue::close().await;
    });
    if let Some(listener) = metrics_listener {
        manager.run(|shutdown| serve(listener, metrics::router(), METRICS_TIMEOUTS, shutdown));
    }
    Ok(manager)
}

async fn listen_or_fail(address: &str, action: &str) -> Result<TcpListener> {
    listen(address).await.map_err(|e| {
        Error::from_display(format!("main: unable to {action}: addr: {address} e: {e}"))
    })
}

pub(super) fn run_crons(manager: &mut Manager, is_all_guest: bool) {
    if !is_all_guest {
        manager.run(retry_load_general_boards);
        manager.run(retry_calculate_user_visit);
        manager.run(retry_load_man_articles);
        manager.run(retry_load_man_article_details);
    }
    manager.run(retry_load_popular_boards);
    manager.run(retry_load_general_articles);
    manager.run(retry_load_article_details);
}
