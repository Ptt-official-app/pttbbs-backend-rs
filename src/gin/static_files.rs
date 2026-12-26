//! `router.Static` and `router.StaticFile`, which serve files through `http.FileServer`.

use std::fs::{File, Metadata};
use std::io::{self, ErrorKind, Read, SeekFrom};
use std::os::unix::fs::MetadataExt;
use std::panic::resume_unwind;
use std::path::{Path, PathBuf};

use axum::body::{Body, Bytes};
use axum::http::header::{
    ACCEPT_RANGES, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, HeaderName, HeaderValue, IF_MATCH,
    IF_MODIFIED_SINCE, IF_NONE_MATCH, IF_RANGE, IF_UNMODIFIED_SINCE, LAST_MODIFIED, LOCATION,
    RANGE,
};
use axum::http::request::Parts;
use axum::http::{HeaderMap, Method, StatusCode};
use axum::response::Response;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio::sync::mpsc;
use tonic::codegen::tokio_stream::wrappers::ReceiverStream;

use super::dates;
use super::mime::type_by_extension;
use super::ranges::{self, Range, RangeError};
use super::sniff::{SNIFF_LENGTH, detect_content_type};
use crate::gocompat::gostring::decode_utf8;
use crate::oidcop::op::response::{HTML, clean_path, empty, text_error};

const CHUNK_LENGTH: u64 = 64 << 10;
const INDEX_PAGE: &[u8] = b"/index.html";
/// gin keeps the names of the files to itself.
const EMPTY_LIST: &str =
    "<!doctype html>\n<meta name=\"viewport\" content=\"width=device-width\">\n<pre>\n</pre>\n";
const NOT_FOUND: &str = "404 page not found";

/// The files below a directory, for the route `{prefix}/*filepath`.
#[derive(Debug, Clone)]
pub struct Directory {
    pub prefix: &'static str,
    pub root: PathBuf,
}

struct Found {
    file: File,
    metadata: Metadata,
}

impl Found {
    fn open(path: &Path) -> io::Result<Self> {
        let file = File::open(path)?;
        let metadata = file.metadata()?;
        Ok(Found { file, metadata })
    }

    fn is_directory(&self) -> bool {
        self.metadata.is_dir()
    }

    /// In seconds since 1970. `None` for 1970 itself, which stands for an unknown time.
    fn modified(&self) -> Option<i64> {
        let modified = (self.metadata.mtime(), self.metadata.mtime_nsec());
        (modified != (0, 0)).then_some(modified.0)
    }
}

impl Directory {
    /// `path` is the unescaped path of the request. `None` if there is no such file, or if it cannot
    /// be read.
    pub async fn serve(&self, request: &Parts, path: &[u8]) -> Option<Response> {
        let (directory, request, path) = (self.clone(), request.clone(), path.to_vec());
        in_background(move || directory.answer(&request, &path)).await
    }

    fn answer(&self, request: &Parts, path: &[u8]) -> Option<Response> {
        let path = path.strip_prefix(self.prefix.as_bytes())?;
        let file = self.locate(path)?;
        let mut found = Found::open(&file).ok()?;
        if !request.uri.path().starts_with(self.prefix) {
            return Some(text_error(StatusCode::NOT_FOUND, NOT_FOUND));
        }
        if path.ends_with(INDEX_PAGE) {
            return Some(local_redirect(request, b"./".to_vec()));
        }

        let name = base(path);
        if !found.is_directory() {
            return Some(match path.ends_with(b"/") {
                // The path may end in another way, such as `app.js/.`.
                false => serve_content(request, found, file_name(&file)),
                // The directory itself is a file.
                true if matches!(name, b"/" | b".") => text_error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "http: attempting to traverse a non-directory",
                ),
                true => local_redirect(request, [b"../", name].concat()),
            });
        }
        if !path.ends_with(b"/") {
            return Some(local_redirect(request, [name, b"/"].concat()));
        }
        let index = self.locate(&[path, INDEX_PAGE].concat());
        if let Some(index) = index.and_then(|index| Found::open(&index).ok()) {
            found = index;
        }
        Some(if found.is_directory() {
            empty_list(request, &found)
        } else {
            serve_content(request, found, &INDEX_PAGE[1..])
        })
    }

    /// `Dir.Open`: a `..` in the path of a request does not lead out of the directory. Symbolic links
    /// in it do.
    fn locate(&self, path: &[u8]) -> Option<PathBuf> {
        let cleaned = clean_path(&[b"/", path].concat());
        let relative = std::str::from_utf8(&cleaned[1..]).ok()?;
        if relative.contains('\0') {
            return None;
        }
        Some(if relative.is_empty() {
            self.root.clone()
        } else {
            self.root.join(relative)
        })
    }
}

/// `http.ServeFile` for a route that has only this file, and its name.
pub async fn serve_file(request: &Parts, path: &Path) -> Response {
    let (request, path) = (request.clone(), path.to_path_buf());
    in_background(move || match Found::open(&path) {
        Ok(found) => {
            let name = file_name(&path);
            if found.is_directory() {
                return local_redirect(&request, [name, b"/"].concat());
            }
            serve_content(&request, found, name)
        }
        Err(e) => match e.kind() {
            ErrorKind::NotFound | ErrorKind::NotADirectory => {
                text_error(StatusCode::NOT_FOUND, NOT_FOUND)
            }
            ErrorKind::PermissionDenied => text_error(StatusCode::FORBIDDEN, "403 Forbidden"),
            _ => text_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "500 Internal Server Error",
            ),
        },
    })
    .await
}

async fn in_background<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    let done = tokio::task::spawn_blocking(work).await;
    // Nothing aborts the work, so the error is a panic.
    done.unwrap_or_else(|e| resume_unwind(e.into_panic()))
}

fn file_name(path: &Path) -> &[u8] {
    path.file_name().unwrap_or_default().as_encoded_bytes()
}

/// `path.Base` for a path that begins with a slash.
fn base(path: &[u8]) -> &[u8] {
    let end = path.iter().rposition(|c| *c != b'/');
    let Some(end) = end else {
        return b"/";
    };
    let path = &path[..=end];
    let start = path.iter().rposition(|c| *c == b'/').map_or(0, |i| i + 1);
    &path[start..]
}

/// The path stays relative, because the server does not know what a proxy has removed from it.
fn local_redirect(request: &Parts, mut path: Vec<u8>) -> Response {
    if let Some(query) = request.uri.query().filter(|query| !query.is_empty()) {
        path.push(b'?');
        path.extend(query.as_bytes());
    }
    for c in &mut path {
        if c.is_ascii_control() {
            *c = b' ';
        }
    }
    let mut response = empty(StatusCode::MOVED_PERMANENTLY);
    if let Ok(location) = HeaderValue::from_bytes(path.trim_ascii()) {
        response.headers_mut().insert(LOCATION, location);
    }
    response
}

fn empty_list(request: &Parts, directory: &Found) -> Response {
    if !is_modified(&request.headers, directory.modified()) {
        return empty(StatusCode::NOT_MODIFIED);
    }
    // gin has already decided on this status when it looks for the file.
    let mut response = empty(StatusCode::NOT_FOUND);
    *response.body_mut() = Body::from(EMPTY_LIST);
    let headers = response.headers_mut();
    headers.insert(CONTENT_TYPE, HTML);
    set_last_modified(headers, directory.modified());
    response
}

/// `http.ServeContent`. The files have no `ETag`.
fn serve_content(request: &Parts, found: Found, name: &[u8]) -> Response {
    let modified = found.modified();
    if let Some(status) = failed_precondition(&request.headers, modified) {
        let mut response = empty(status);
        set_last_modified(response.headers_mut(), modified);
        return response;
    }

    let content_type = content_type(&found.file, name);
    let size = found.metadata.len();
    let ranges = match wanted_ranges(&request.headers, &found, size) {
        Ok(ranges) => ranges,
        Err(e) => {
            let mut response = text_error(StatusCode::RANGE_NOT_SATISFIABLE, e.text());
            if e == RangeError::NoOverlap {
                let headers = response.headers_mut();
                headers.insert(CONTENT_RANGE, header_value(format!("bytes */{size}")));
            }
            return response;
        }
    };

    let mut response = empty(if ranges.is_empty() {
        StatusCode::OK
    } else {
        StatusCode::PARTIAL_CONTENT
    });
    let headers = response.headers_mut();
    set_last_modified(headers, modified);
    headers.insert(ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    let parts = match ranges[..] {
        [] => {
            headers.insert(CONTENT_TYPE, header_value(content_type));
            vec![Part::Content(Range {
                start: 0,
                length: size,
            })]
        }
        [range] => {
            headers.insert(CONTENT_TYPE, header_value(content_type));
            headers.insert(CONTENT_RANGE, header_value(range.content_range(size)));
            vec![Part::Content(range)]
        }
        _ => {
            let boundary: [u8; 30] = rand::random();
            let boundary: String = boundary.iter().map(|b| format!("{b:02x}")).collect();
            let multipart = format!("multipart/byteranges; boundary={boundary}");
            headers.insert(CONTENT_TYPE, header_value(multipart));
            multipart_body(&ranges, &boundary, &content_type, size)
        }
    };
    let length: u64 = parts.iter().map(Part::length).sum();
    headers.insert(CONTENT_LENGTH, length.into());
    if request.method != Method::HEAD {
        *response.body_mut() = body(found.file, parts);
    }
    response
}

fn header_value(value: String) -> HeaderValue {
    // Only the types in the files of the system could hold something that is not allowed.
    HeaderValue::try_from(value).unwrap_or(HeaderValue::from_static(""))
}

fn header(headers: &HeaderMap, name: HeaderName) -> String {
    let value = headers.get(name);
    value.map_or_else(String::new, |value| decode_utf8(value.as_bytes()))
}

fn set_last_modified(headers: &mut HeaderMap, modified: Option<i64>) {
    if let Some(modified) = modified.and_then(dates::format) {
        headers.insert(LAST_MODIFIED, header_value(modified));
    }
}

/// `checkPreconditions` without the range.
fn failed_precondition(headers: &HeaderMap, modified: Option<i64>) -> Option<StatusCode> {
    let if_match = header(headers, IF_MATCH);
    let is_refused = if if_match.is_empty() {
        let since = dates::parse(&header(headers, IF_UNMODIFIED_SINCE));
        since
            .zip(modified)
            .is_some_and(|(since, modified)| modified > since)
    } else {
        !includes_any(&if_match)
    };
    if is_refused {
        return Some(StatusCode::PRECONDITION_FAILED);
    }

    let if_none_match = header(headers, IF_NONE_MATCH);
    let is_known = if if_none_match.is_empty() {
        !is_modified(headers, modified)
    } else {
        includes_any(&if_none_match)
    };
    is_known.then_some(StatusCode::NOT_MODIFIED)
}

fn is_modified(headers: &HeaderMap, modified: Option<i64>) -> bool {
    let since = dates::parse(&header(headers, IF_MODIFIED_SINCE));
    since
        .zip(modified)
        .is_none_or(|(since, modified)| modified > since)
}

/// Whether a list of tags has a `*`. No tag is that of a file, because files have none.
fn includes_any(tags: &str) -> bool {
    let mut rest = tags.trim_ascii();
    loop {
        rest = rest.trim_start_matches([',', ' ', '\t']);
        if rest.starts_with('*') {
            return true;
        }
        match skip_tag(rest) {
            Some(after) => rest = after,
            None => return false,
        }
    }
}

/// What comes after a tag such as `"x"` or `W/"x"`.
fn skip_tag(text: &str) -> Option<&str> {
    let text = text.strip_prefix("W/").unwrap_or(text);
    let (tag, rest) = text.strip_prefix('"')?.split_once('"')?;
    let is_valid = |c: char| !c.is_ascii() || c.is_ascii_graphic();
    tag.chars().all(is_valid).then_some(rest)
}

fn wanted_ranges(headers: &HeaderMap, found: &Found, size: u64) -> Result<Vec<Range>, RangeError> {
    let if_range = header(headers, IF_RANGE);
    // Unlike the other headers, this one also counts for a file from 1970.
    if !if_range.is_empty() && dates::parse(&if_range) != Some(found.metadata.mtime()) {
        return Ok(Vec::new());
    }
    ranges::parse(&header(headers, RANGE), size)
}

fn content_type(mut file: &File, name: &[u8]) -> String {
    let name = decode_utf8(name);
    let extension = name.rfind('.').map_or("", |dot| &name[dot..]);
    if let Some(content_type) = type_by_extension(extension) {
        return content_type.to_string();
    }
    let mut start = Vec::with_capacity(SNIFF_LENGTH);
    // An error shows again when the file is sent.
    let _ = (&mut file)
        .take(SNIFF_LENGTH as u64)
        .read_to_end(&mut start);
    detect_content_type(&start).to_string()
}

/// What the body of a response is made of.
enum Part {
    Text(String),
    Content(Range),
}

impl Part {
    fn length(&self) -> u64 {
        match self {
            Part::Text(text) => text.len() as u64,
            Part::Content(range) => range.length,
        }
    }
}

fn multipart_body(ranges: &[Range], boundary: &str, content_type: &str, size: u64) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut line_break = "";
    for range in ranges {
        let content_range = range.content_range(size);
        parts.push(Part::Text(format!(
            "{line_break}--{boundary}\r\nContent-Range: {content_range}\r\nContent-Type: {content_type}\r\n\r\n"
        )));
        parts.push(Part::Content(*range));
        line_break = "\r\n";
    }
    parts.push(Part::Text(format!("\r\n--{boundary}--\r\n")));
    parts
}

fn body(file: File, parts: Vec<Part>) -> Body {
    let (sender, receiver) = mpsc::channel(1);
    tokio::spawn(async move {
        if let Err(e) = send(file.into(), parts, &sender).await {
            // The client sees that the connection ends too early.
            let _ = sender.send(Err(e)).await;
        }
    });
    Body::from_stream(ReceiverStream::new(receiver))
}

/// Stops when the client is gone.
async fn send(
    mut file: tokio::fs::File,
    parts: Vec<Part>,
    sender: &mpsc::Sender<io::Result<Bytes>>,
) -> io::Result<()> {
    for part in parts {
        let range = match part {
            Part::Text(text) => {
                if sender.send(Ok(text.into())).await.is_err() {
                    return Ok(());
                }
                continue;
            }
            Part::Content(range) => range,
        };
        file.seek(SeekFrom::Start(range.start)).await?;
        let mut rest = (&mut file).take(range.length);
        while rest.limit() > 0 {
            let length = rest.limit().min(CHUNK_LENGTH);
            let mut chunk = Vec::with_capacity(length as usize);
            if rest.read_buf(&mut chunk).await? == 0 {
                return Err(ErrorKind::UnexpectedEof.into());
            }
            if sender.send(Ok(chunk.into())).await.is_err() {
                return Ok(());
            }
        }
    }
    Ok(())
}
