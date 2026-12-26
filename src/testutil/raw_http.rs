//! HTTP/1.1 as bytes, for what a client or a server library would hide or correct.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

use super::block_on;

/// A request or a response.
#[derive(Debug, Clone, Default)]
pub struct Message {
    /// The first line.
    pub start: String,
    /// The names are in lower case. Sorted by name; fields with the same name keep their order.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    /// The connection ended before the body did.
    pub is_cut: bool,
}

impl Message {
    /// The values of a header, separated by `|`.
    pub fn header(&self, name: &str) -> String {
        let headers = self.headers.iter().filter(|(n, _)| n == name);
        let values: Vec<&str> = headers.map(|(_, value)| value.as_str()).collect();
        values.join("|")
    }

    /// Path and query of a request.
    pub fn target(&self) -> &str {
        self.start.split(' ').nth(1).unwrap_or_default()
    }
}

enum Framing {
    Length(usize),
    Chunked,
    UntilClose,
}

/// Reads the next request, or the response to one with this method. `None` if there is none.
pub async fn read_message(
    stream: &mut (impl AsyncBufRead + Unpin),
    response_to: Option<&str>,
) -> Option<Message> {
    let mut message = read_head(stream).await?;
    read_body(stream, &mut message, response_to).await;
    Some(message)
}

async fn read_head(stream: &mut (impl AsyncBufRead + Unpin)) -> Option<Message> {
    let mut message = Message {
        start: read_line(stream).await?,
        ..Message::default()
    };
    loop {
        let line = read_line(stream).await?;
        if line.is_empty() {
            break;
        }
        let (name, value) = line.split_once(':').unwrap();
        let value = value.trim_matches(' ').to_string();
        message.headers.push((name.to_lowercase(), value));
    }
    message.headers.sort_by(|a, b| a.0.cmp(&b.0));
    Some(message)
}

async fn read_body(
    stream: &mut (impl AsyncBufRead + Unpin),
    message: &mut Message,
    response_to: Option<&str>,
) {
    let status = message.start.split(' ').nth(1).unwrap_or_default();
    let has_no_body = response_to == Some("HEAD")
        || response_to.is_some() && (status.starts_with('1') || ["204", "304"].contains(&status));
    let length = message.header("content-length");
    let framing = if has_no_body {
        Framing::Length(0)
    } else if !message.header("transfer-encoding").is_empty() {
        Framing::Chunked
    } else if !length.is_empty() {
        Framing::Length(length.parse().unwrap())
    } else if response_to.is_some() {
        Framing::UntilClose
    } else {
        Framing::Length(0)
    };
    match framing {
        Framing::Length(length) => {
            let mut body = stream.take(length as u64);
            // An error is a connection that was reset.
            let _ = body.read_to_end(&mut message.body).await;
            message.is_cut = message.body.len() < length;
        }
        Framing::Chunked => {
            let read = read_chunks(stream, message).await;
            message.is_cut = read.is_none();
        }
        Framing::UntilClose => {
            message.is_cut = stream.read_to_end(&mut message.body).await.is_err();
        }
    }
}

/// Trailers become headers with a `+` in front of their name.
async fn read_chunks(
    stream: &mut (impl AsyncBufRead + Unpin),
    message: &mut Message,
) -> Option<()> {
    loop {
        let size = usize::from_str_radix(&read_line(stream).await?, 16).unwrap();
        if size == 0 {
            break;
        }
        let mut chunk = vec![0; size];
        stream.read_exact(&mut chunk).await.ok()?;
        message.body.extend(chunk);
        read_line(stream).await?;
    }
    loop {
        let line = read_line(stream).await?;
        if line.is_empty() {
            return Some(());
        }
        let (name, value) = line.split_once(": ").unwrap();
        let name = format!("+{}", name.to_lowercase());
        message.headers.push((name, value.to_string()));
    }
}

/// `None` at the end of the stream, or for something that is not HTTP, such as TLS.
async fn read_line(stream: &mut (impl AsyncBufRead + Unpin)) -> Option<String> {
    let mut line = Vec::new();
    stream.read_until(b'\n', &mut line).await.ok()?;
    let line = String::from_utf8(line).ok()?;
    line.strip_suffix("\r\n").map(str::to_string)
}

/// Sends a request and reads the response. `None` if the connection ends without one. The parts
/// are sent with pauses.
pub async fn send(address: &str, method: &str, parts: &[&[u8]]) -> Option<Message> {
    let mut stream = BufReader::new(TcpStream::connect(address).await.unwrap());
    exchange(&mut stream, method, parts).await
}

/// The response may come before the end of the request.
pub async fn exchange(
    stream: &mut BufReader<TcpStream>,
    method: &str,
    parts: &[&[u8]],
) -> Option<Message> {
    let (read_half, mut write_half) = stream.get_mut().split();
    let writes = async {
        for (i, part) in parts.iter().enumerate() {
            if i > 0 {
                tokio::time::sleep(PAUSE).await;
            }
            // The other side may have closed the connection after its response.
            if write_half.write_all(part).await.is_err() {
                return;
            }
        }
    };
    let reads = async {
        let mut read_half = BufReader::new(read_half);
        loop {
            let message = read_message(&mut read_half, Some(method)).await?;
            if !message.start.starts_with("HTTP/1.1 100") {
                return Some(message);
            }
        }
    };
    tokio::join!(writes, reads).1
}

pub const PAUSE: Duration = Duration::from_millis(1300);

/// What an upstream does with a request.
#[derive(Debug, Clone, Default)]
pub struct Reply {
    /// Sent with pauses.
    pub parts: Vec<Vec<u8>>,
    /// Closes the connection after that, also if it has not read the body yet.
    pub closes: bool,
    /// Answers after the head of the request, and reads the body then.
    pub is_early: bool,
    /// Pauses before it reads the body.
    pub reads_late: bool,
}

/// A server that answers every request with the reply that is set, as it is. It stops when it is
/// dropped.
pub struct RawUpstream {
    pub address: String,
    state: Arc<Mutex<UpstreamState>>,
    server: JoinHandle<()>,
}

#[derive(Default)]
struct UpstreamState {
    reply: Reply,
    /// For the requests to a target, before `reply`.
    replies: HashMap<String, Reply>,
    received: Vec<Message>,
    /// The targets of the requests of which it has the head only.
    unfinished: Vec<String>,
}

impl RawUpstream {
    pub fn start() -> Self {
        let listener = block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let state: Arc<Mutex<UpstreamState>> = Arc::default();
        let shared = state.clone();
        let server = super::spawn(async move {
            loop {
                let (stream, _) = listener.accept().await.unwrap();
                tokio::spawn(serve(stream, shared.clone()));
            }
        });
        RawUpstream {
            address,
            state,
            server,
        }
    }

    pub fn set_reply(&self, reply: Reply) {
        self.state.lock().unwrap().reply = reply;
    }

    pub fn set_reply_to(&self, target: &str, reply: Reply) {
        let mut state = self.state.lock().unwrap();
        state.replies.insert(target.to_string(), reply);
    }

    /// The requests to a target since the last call.
    pub fn received_at(&self, target: &str) -> Vec<Message> {
        let mut state = self.state.lock().unwrap();
        let received = state.received.extract_if(.., |m| m.target() == target);
        received.collect()
    }

    /// The requests since the last call.
    pub fn received(&self) -> Vec<Message> {
        std::mem::take(&mut self.state.lock().unwrap().received)
    }

    /// Whether there is a request whose body has not come to its end.
    pub fn is_reading(&self) -> bool {
        !self.state.lock().unwrap().unfinished.is_empty()
    }

    pub fn is_reading_at(&self, target: &str) -> bool {
        let state = self.state.lock().unwrap();
        state
            .unfinished
            .iter()
            .any(|unfinished| unfinished == target)
    }
}

impl Drop for RawUpstream {
    fn drop(&mut self) {
        self.server.abort();
    }
}

async fn serve(stream: TcpStream, state: Arc<Mutex<UpstreamState>>) {
    let mut stream = BufReader::new(stream);
    while let Some(mut request) = read_head(&mut stream).await {
        let reply = {
            let mut state = state.lock().unwrap();
            state.unfinished.push(request.target().to_string());
            let reply = state.replies.get(request.target());
            reply.unwrap_or(&state.reply).clone()
        };
        if reply.is_early {
            write_parts(&mut stream, &reply.parts).await;
            if reply.closes {
                request.is_cut = true;
            }
        }
        if reply.reads_late {
            tokio::time::sleep(PAUSE).await;
        }
        if !request.is_cut {
            read_body(&mut stream, &mut request, None).await;
        }
        {
            let mut state = state.lock().unwrap();
            let unfinished = &mut state.unfinished;
            let position = unfinished.iter().position(|t| t == request.target());
            unfinished.remove(position.unwrap());
            state.received.push(request);
        }
        if !reply.is_early {
            write_parts(&mut stream, &reply.parts).await;
        }
        if reply.closes {
            return;
        }
    }
}

async fn write_parts(stream: &mut BufReader<TcpStream>, parts: &[Vec<u8>]) {
    for (i, part) in parts.iter().enumerate() {
        if i > 0 {
            tokio::time::sleep(PAUSE).await;
        }
        // The other side may be gone.
        if stream.write_all(part).await.is_err() {
            return;
        }
    }
}
