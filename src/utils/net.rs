use std::error::Error as StdError;
use std::io;

/// The text of a system error in Go: Rust writes "Connection refused (os error 111)".
pub(crate) fn io_error_text(error: &io::Error) -> String {
    let text = error.to_string();
    let text = text
        .split_once(" (os error")
        .map_or(&*text, |(text, _)| text);
    text.to_lowercase()
}

/// What Go's `net.Dial("tcp", "host:port")` returns after `error`.
pub(crate) async fn dial_error(host: &str, port: u16, error: &io::Error) -> String {
    let host = host.trim_matches(['[', ']']);
    let mut addresses = match tokio::net::lookup_host((host, port)).await {
        Ok(addresses) => addresses,
        // Go also names the DNS server here.
        Err(_) => return format!("dial tcp: lookup {host}: no such host"),
    };
    let address = addresses
        .next()
        .map_or_else(|| format!("{host}:{port}"), |address| address.to_string());
    if error.kind() == io::ErrorKind::TimedOut && error.raw_os_error().is_none() {
        return format!("dial tcp {address}: i/o timeout");
    }
    format!("dial tcp {address}: connect: {}", io_error_text(error))
}

/// The errors that led to `error`, from the outermost one.
pub(super) fn error_chain<'a>(
    error: &'a (dyn StdError + 'static),
) -> impl Iterator<Item = &'a (dyn StdError + 'static)> {
    std::iter::successors(Some(error), |&error| error.source())
}
