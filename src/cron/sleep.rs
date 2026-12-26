use tokio::sync::watch;

use crate::gocompat::Duration;
use crate::gocompat::error::Result;
use crate::gocompat::panic::{panic_message, recover};
use crate::gocompat::strconv::format_fmt_float;

/// The context of Go. It is done when the sender has sent `true`, or is gone.
pub type ShutdownSignal = watch::Receiver<bool>;

pub(super) fn is_done(ctx: &ShutdownSignal) -> bool {
    *ctx.borrow() || ctx.has_changed().is_err()
}

/// Sleeps and returns true, or returns false as soon as `ctx` is done, so that the loops do not
/// block the shutdown.
pub async fn sleep_ctx(ctx: &ShutdownSignal, d: Duration) -> bool {
    let mut ctx = ctx.clone();
    let done = async {
        let _ = ctx.wait_for(|is_done| *is_done).await;
    };
    tokio::select! {
        biased;
        () = done => false,
        () = tokio::time::sleep(d.to_std()) => true,
    }
}

/// How Go prints `d.Seconds()` in a log.
pub(super) fn seconds_text(d: Duration) -> String {
    format_fmt_float(d.seconds(), 64)
}

/// Runs one round of a loop. A panic only fails that round instead of ending the loop.
pub async fn run_recovered(name: &str, round: impl Future<Output = Result<()>>) {
    if let Err(panic) = recover(round).await {
        tracing::error!("{name}: Recovered r: {}", panic_message(&*panic));
    }
}
