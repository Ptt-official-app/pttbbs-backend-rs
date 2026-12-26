//! The signals that end the program.

use std::ffi::c_int;
use std::io;

use tokio::signal::unix::{Signal, SignalKind, signal};

unsafe extern "C" {
    #[link_name = "signal"]
    safe fn set_action(signal: c_int, action: usize) -> usize;
    safe fn raise(signal: c_int) -> c_int;
}

/// `SIG_DFL`
const DEFAULT_ACTION: usize = 0;

const SIGTSTP: c_int = if cfg!(target_os = "macos") { 18 } else { 20 };

/// The status of a Go program that its signal has not ended.
const SURVIVOR: i32 = 2;

pub(super) struct Signals {
    interrupt: Signal,
    terminate: Signal,
}

impl Signals {
    pub(super) fn new() -> io::Result<Self> {
        Ok(Signals {
            interrupt: signal(SignalKind::interrupt())?,
            terminate: signal(SignalKind::terminate())?,
        })
    }

    /// The next SIGINT or SIGTERM.
    pub(super) async fn next(&mut self) -> Ending {
        tokio::select! {
            _ = self.interrupt.recv() => Ending { name: "SIGINT", kind: SignalKind::interrupt() },
            _ = self.terminate.recv() => Ending { name: "SIGTERM", kind: SignalKind::terminate() },
        }
    }

    /// Waits for the signal to shut down like `appleboy/graceful`, which also ignores SIGTSTP
    /// meanwhile.
    pub(super) async fn shutdown_requested(&mut self) -> io::Result<()> {
        let pid = std::process::id();
        let mut keyboard_stop = signal(SignalKind::from_raw(SIGTSTP))?;
        let ending = loop {
            tokio::select! {
                ending = self.next() => break ending,
                _ = keyboard_stop.recv() => tracing::info!("PID {pid}. Received stopped."),
            }
        };
        set_action(SIGTSTP, DEFAULT_ACTION);
        tracing::info!("PID {pid}. Received {}. Shutting down...", ending.name);
        Ok(())
    }
}

pub(super) struct Ending {
    name: &'static str,
    kind: SignalKind,
}

impl Ending {
    /// Ends the program as if it did not handle the signal.
    pub(super) fn end_program(&self) -> ! {
        let signal = self.kind.as_raw_value();
        set_action(signal, DEFAULT_ACTION);
        raise(signal);
        // The first process of a container gets no signal with the default action.
        std::process::exit(SURVIVOR)
    }
}
