use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::pin::pin;
use std::task::Poll;

/// Go's `recover` in a `defer`: the error is what the panic has thrown.
pub async fn recover<T>(work: impl Future<Output = T>) -> std::thread::Result<T> {
    let mut work = pin!(work);
    let result = std::future::poll_fn(|cx| {
        let poll = catch_unwind(AssertUnwindSafe(|| work.as_mut().poll(cx)));
        match poll {
            Ok(poll) => poll.map(Ok),
            Err(panic) => Poll::Ready(Err(panic)),
        }
    });
    result.await
}

/// The text of `panic!`, or an empty string for another value.
pub fn panic_message(panic: &(dyn Any + Send)) -> &str {
    if let Some(message) = panic.downcast_ref::<String>() {
        return message;
    }
    panic.downcast_ref::<&str>().copied().unwrap_or_default()
}
