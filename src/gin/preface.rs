//! What `net/http` makes of a client that starts with HTTP/2. The server does not speak it without
//! TLS, but the first line of the preface is a request that the router gets.

const FIRST_LINE: &[u8] = b"PRI * HTTP/2.0";
const READABLE_LINE: &[u8] = b"PRI * HTTP/1.1";
/// hyper refuses a request with it in the version.
const UNREADABLE: u8 = b'x';

/// In the extensions of a request that has said `HTTP/2.0`.
#[derive(Debug, Clone, Copy)]
pub struct Http2Preface;

/// Writes HTTP/1.1 in the place of HTTP/2.0, because hyper would switch to HTTP/2 otherwise.
#[derive(Debug)]
pub struct PrefaceReader {
    /// `None` when the connection has begun in another way.
    n_matched: Option<usize>,
}

impl Default for PrefaceReader {
    fn default() -> Self {
        PrefaceReader { n_matched: Some(0) }
    }
}

impl PrefaceReader {
    /// Takes the next bytes of the connection. True when they complete the line.
    pub fn read(&mut self, bytes: &mut [u8]) -> bool {
        for byte in bytes {
            let Some(n_matched) = self.n_matched else {
                return false;
            };
            if n_matched == FIRST_LINE.len() && matches!(*byte, b'\r' | b'\n') {
                self.n_matched = None;
                return true;
            }
            if FIRST_LINE.get(n_matched) == Some(byte) {
                *byte = READABLE_LINE[n_matched];
                self.n_matched = Some(n_matched + 1);
                continue;
            }
            self.n_matched = None;
            // The client did not say the version that hyper would read.
            if FIRST_LINE[..n_matched] != READABLE_LINE[..n_matched] {
                *byte = UNREADABLE;
            }
        }
        false
    }
}
