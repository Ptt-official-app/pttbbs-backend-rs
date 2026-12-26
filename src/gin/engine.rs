//! The engine of gin with the middlewares of `newGinEngine`, on top of `axum::serve`.

use std::convert::Infallible;
use std::future::{Ready, ready};
use std::net::SocketAddr;
use std::panic::resume_unwind;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Instant;

use axum::body::Body;
use axum::extract::{ConnectInfo, Request};
use axum::handler::Handler;
use axum::http::header::{CONTENT_TYPE, HOST, HeaderValue, TRANSFER_ENCODING, VARY};
use axum::http::request::Parts;
use axum::http::{HeaderMap, Method, StatusCode, Version};
use axum::response::Response;
use axum::serve::{IncomingStream, Listener};
use tower::Service;

use super::TrustedProxies;
use super::connection::RawAnswer;
use super::cors::{Cors, Decision};
use super::logger::{Access, Output, standard_output};
use super::preface::Http2Preface;
use super::redirect::redirect_trailing_slash;
use super::route::{Found, MatchedRoute, Pattern, find};
use super::server::Handling;
use super::static_files::{Directory, serve_file};
use super::unread_body::{Rest, announce_close, discard, lend};
use crate::api::ClientIP;
use crate::gocompat::panic::recover;
use crate::metrics::gin_middleware;
use crate::oidcop::op::response::empty;
use crate::utils::url::unescape;

/// What the server of `net/http` reads of the body of `OPTIONS *`.
const MAX_OPTIONS_BYTES: u64 = 4 << 10;

const REFUSAL_TYPE: &str = "text/plain; charset=utf-8";

type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send>>;
type BoxHandler = Box<dyn Fn(Request) -> BoxFuture<Response> + Send + Sync>;

/// Put this in the extensions of a response whose headers are added to those of the middlewares. The
/// headers of other responses replace those with the same name, except for `Vary`.
#[derive(Debug, Clone, Copy)]
pub struct AddHeaders;

pub struct Engine {
    trusted_proxies: TrustedProxies,
    headers: HeaderMap,
    cors: Option<Cors>,
    methods: Vec<MethodRoutes>,
    no_route: Option<BoxHandler>,
    output: Output,
}

struct MethodRoutes {
    method: Method,
    patterns: Vec<Pattern>,
    /// One for each of the patterns.
    endpoints: Vec<Endpoint>,
}

struct Endpoint {
    name: &'static str,
    action: Action,
}

enum Action {
    Handler(BoxHandler),
    Directory(Directory),
    File(PathBuf),
}

/// `gin.RouteInfo`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteInfo<'a> {
    pub method: &'a Method,
    pub path: &'a str,
    /// The name of the type of the handler.
    pub handler: &'static str,
}

impl Engine {
    /// Every answer has the headers, unless the engine answers in place of the routes.
    pub fn new(trusted_proxies: TrustedProxies, headers: HeaderMap) -> Self {
        Engine {
            trusted_proxies,
            headers,
            cors: None,
            methods: Vec::new(),
            no_route: None,
            output: standard_output(),
        }
    }

    /// Where the access log goes instead of the standard output.
    #[cfg(test)]
    pub fn log_to(&mut self, output: Output) {
        self.output = output;
    }

    pub fn use_cors(&mut self, cors: Cors) {
        self.cors = Some(cors);
    }

    pub fn get<T: 'static>(&mut self, path: &str, handler: impl Handler<T, ()>) {
        self.handle(Method::GET, path, handler);
    }

    pub fn post<T: 'static>(&mut self, path: &str, handler: impl Handler<T, ()>) {
        self.handle(Method::POST, path, handler);
    }

    pub fn options<T: 'static>(&mut self, path: &str, handler: impl Handler<T, ()>) {
        self.handle(Method::OPTIONS, path, handler);
    }

    pub fn handle<T: 'static, H: Handler<T, ()>>(
        &mut self,
        method: Method,
        path: &str,
        handler: H,
    ) {
        let action = Action::Handler(boxed(handler));
        self.add(method, path, std::any::type_name::<H>(), action);
    }

    /// `router.Static`: the files in a directory.
    pub fn directory(&mut self, prefix: &'static str, root: PathBuf) {
        for method in [Method::GET, Method::HEAD] {
            let root = root.clone();
            let action = Action::Directory(Directory { prefix, root });
            self.add(method, &format!("{prefix}/*filepath"), "directory", action);
        }
    }

    /// `router.StaticFile`.
    pub fn file(&mut self, path: &str, file: PathBuf) {
        for method in [Method::GET, Method::HEAD] {
            self.add(method, path, "file", Action::File(file.clone()));
        }
    }

    /// `router.NoRoute`: also for a method that the path does not have, and for a missing file.
    pub fn no_route<T: 'static>(&mut self, handler: impl Handler<T, ()>) {
        self.no_route = Some(boxed(handler));
    }

    fn add(&mut self, method: Method, path: &str, name: &'static str, action: Action) {
        let index = self.methods.iter().position(|each| each.method == method);
        let index = index.unwrap_or_else(|| {
            self.methods.push(MethodRoutes {
                method,
                patterns: Vec::new(),
                endpoints: Vec::new(),
            });
            self.methods.len() - 1
        });
        let routes = &mut self.methods[index];
        routes.patterns.push(Pattern::new(path));
        routes.endpoints.push(Endpoint { name, action });
    }

    /// `router.Routes`.
    pub fn routes(&self) -> impl Iterator<Item = RouteInfo<'_>> {
        self.methods.iter().flat_map(|routes| {
            let handlers = routes.patterns.iter().zip(&routes.endpoints);
            handlers.map(|(pattern, endpoint)| RouteInfo {
                method: &routes.method,
                path: pattern.full_path(),
                handler: endpoint.name,
            })
        })
    }

    /// `peer` is the other end of the connection.
    pub async fn answer(self: Arc<Self>, peer: SocketAddr, request: Request) -> Response {
        let (parts, body) = request.into_parts();
        let is_last = is_http2_preface(&parts);
        let (request, unread) = lend(Request::from_parts(parts, body));
        let mut response = self.route(peer, request).await;
        if is_last {
            announce_close(&mut response);
        }
        match unread {
            Some(unread) => unread.settle(response).await,
            None => response,
        }
    }

    async fn route(self: Arc<Self>, peer: SocketAddr, request: Request) -> Response {
        let (mut parts, mut body) = request.into_parts();
        let path = match checked_path(&parts) {
            Ok(path) => path,
            Err(refusal) => return refusal,
        };
        if parts.method == Method::OPTIONS && path == b"*" {
            let mut response = empty(StatusCode::OK);
            if discard(&mut body, MAX_OPTIONS_BYTES).await != Rest::Nothing {
                announce_close(&mut response);
            }
            return response;
        }

        let routes = self.methods.iter().enumerate();
        let mut routes = routes.filter(|(_, routes)| routes.method == parts.method);
        let mut endpoint = None;
        let mut route = MatchedRoute::default();
        if let Some((method, routes)) = routes.next() {
            match find(&routes.patterns, &path) {
                Found::Route(index) => {
                    endpoint = Some((method, index));
                    route = routes.patterns[index].route(&path);
                }
                Found::Redirect if parts.method != Method::CONNECT => {
                    return redirect_trailing_slash(&parts, &path);
                }
                Found::Redirect | Found::Nothing => {}
            }
        }

        let client_ip = self.trusted_proxies.client_ip(peer, &parts.headers);
        parts.extensions.insert(ConnectInfo(peer));
        parts.extensions.insert(ClientIP(client_ip));
        parts.extensions.insert(route);
        let handling = parts.extensions.remove::<Handling>();
        // A server drops the future of a handler when the client goes away. A task of its own runs
        // to its end, so nothing stops halfway, and it is logged and counted.
        let handled = tokio::spawn(async move {
            let _handling = handling;
            let request = Request::from_parts(parts, body);
            self.handle_logged(request, &path, endpoint).await
        });
        // Nothing aborts the task, so the error is a panic.
        handled
            .await
            .unwrap_or_else(|error| resume_unwind(error.into_panic()))
    }

    /// The middlewares: the log, the metrics, and then those that see a panic.
    async fn handle_logged(
        &self,
        request: Request,
        path: &[u8],
        endpoint: Option<(usize, usize)>,
    ) -> Response {
        let start = Instant::now();
        let method = request.method().clone();
        let extensions = request.extensions();
        let ClientIP(client_ip) = extensions.get().cloned().unwrap_or_default();
        let route: MatchedRoute = extensions.get().cloned().unwrap_or_default();
        let mut logged_path = path.to_vec();
        if let Some(query) = request.uri().query().filter(|query| !query.is_empty()) {
            logged_path.push(b'?');
            logged_path.extend(query.as_bytes());
        }

        let endpoint = endpoint.map(|(method, index)| &self.methods[method].endpoints[index]);
        let answered = self.recover(request, path, endpoint);
        let response = gin_middleware(&method, &route.full_path, answered).await;

        let access = Access {
            status: response.status(),
            latency: start.elapsed(),
            client_ip: &client_ip,
            method: method.as_str(),
            path: &logged_path,
        };
        access.write(&self.output);
        response
    }

    /// `gin.Recovery`. What the middlewares have set stays when a handler panics.
    async fn recover(
        &self,
        request: Request,
        path: &[u8],
        endpoint: Option<&Endpoint>,
    ) -> Response {
        let mut headers = self.headers.clone();
        let answered = recover(self.handle_request(request, path, endpoint, &mut headers));
        let mut response = match answered.await {
            Ok(response) => response,
            Err(_) => empty(StatusCode::INTERNAL_SERVER_ERROR),
        };
        let is_added = response.extensions().get::<AddHeaders>().is_some();
        let own = std::mem::replace(response.headers_mut(), headers);
        let headers = response.headers_mut();
        for name in own.keys() {
            if !is_added && name != VARY {
                headers.remove(name);
            }
            for value in own.get_all(name) {
                headers.append(name, value.clone());
            }
        }
        response
    }

    async fn handle_request(
        &self,
        request: Request,
        path: &[u8],
        endpoint: Option<&Endpoint>,
        headers: &mut HeaderMap,
    ) -> Response {
        let (parts, body) = request.into_parts();
        if let Some(cors) = &self.cors {
            match cors.decide(&parts) {
                Decision::Continue(cors_headers) => headers.extend(cors_headers),
                Decision::Answer(status, cors_headers) => {
                    headers.extend(cors_headers);
                    return empty(status);
                }
            }
        }
        match endpoint.map(|endpoint| &endpoint.action) {
            Some(Action::Handler(handler)) => handler(Request::from_parts(parts, body)).await,
            Some(Action::File(file)) => serve_file(&parts, file).await,
            Some(Action::Directory(directory)) => match directory.serve(&parts, path).await {
                Some(response) => response,
                None => self.answer_no_route(Request::from_parts(parts, body)).await,
            },
            None => self.answer_no_route(Request::from_parts(parts, body)).await,
        }
    }

    async fn answer_no_route(&self, request: Request) -> Response {
        match &self.no_route {
            Some(handler) => handler(request).await,
            None => empty(StatusCode::NOT_FOUND),
        }
    }
}

fn boxed<T: 'static, H: Handler<T, ()>>(handler: H) -> BoxHandler {
    Box::new(move |request| Box::pin(handler.clone().call(request, ())))
}

/// The name of the server that the client wants, without user and password.
pub(super) fn host(request: &Parts) -> &[u8] {
    match request.uri.authority() {
        Some(authority) => {
            let authority = authority.as_str();
            let host = authority.rsplit_once('@').map(|(_, host)| host);
            host.unwrap_or(authority).as_bytes()
        }
        None => request
            .headers
            .get(HOST)
            .map_or(b"", |host| host.as_bytes()),
    }
}

/// `Request.isH2Upgrade`
fn is_http2_preface(request: &Parts) -> bool {
    request.extensions.get::<Http2Preface>().is_some() && request.headers.is_empty()
}

/// The unescaped path, or the answer of `net/http` to a request that no router sees.
fn checked_path(request: &Parts) -> Result<Vec<u8>, Response> {
    let uri = &request.uri;
    let is_only_host = uri.authority().is_some() && uri.scheme().is_none();
    let Ok(path) = unescape(uri.path()) else {
        return Err(bad_request(""));
    };
    if is_only_host && request.method != Method::CONNECT {
        return Err(bad_request(""));
    }
    if is_http2_preface(request) {
        return Ok(path);
    }
    let mut hosts = request.headers.get_all(HOST).iter();
    let hosts = (hosts.next(), hosts.next());
    if hosts.1.is_none() && !is_known_encoding(&request.headers) {
        let text = "Unsupported transfer encoding";
        let status = StatusCode::NOT_IMPLEMENTED;
        return Err(refusal(status, "501 Not Implemented", text));
    }
    match hosts {
        (None, _) if request.version == Version::HTTP_11 && request.method != Method::CONNECT => {
            Err(bad_request(": missing required Host header"))
        }
        (Some(_), Some(_)) => Err(bad_request("")),
        (Some(host), None) if !host.as_bytes().iter().all(|c| is_host_byte(*c)) => {
            Err(bad_request(": malformed Host header"))
        }
        _ => Ok(path),
    }
}

/// `net/http` knows no encoding but `chunked`. hyper also accepts others before it.
fn is_known_encoding(headers: &HeaderMap) -> bool {
    let mut encodings = headers.get_all(TRANSFER_ENCODING).iter();
    match (encodings.next(), encodings.next()) {
        (None, _) => true,
        (Some(encoding), None) => encoding.as_bytes().eq_ignore_ascii_case(b"chunked"),
        _ => false,
    }
}

fn is_host_byte(c: u8) -> bool {
    c.is_ascii_alphanumeric() || b"!$%&()*+,-.:;=['_~]".contains(&c)
}

fn bad_request(reason: &str) -> Response {
    let text = format!("400 Bad Request{reason}");
    refusal(StatusCode::BAD_REQUEST, &text, &text)
}

/// Go writes these answers itself, without a date or a length and with a text of its own after the
/// status.
fn refusal(status: StatusCode, status_line: &str, text: &str) -> Response {
    let raw = format!(
        "HTTP/1.1 {status_line}\r\nContent-Type: {REFUSAL_TYPE}\r\nConnection: close\r\n\r\n{text}"
    );
    let mut response = empty(status);
    response.extensions_mut().insert(RawAnswer(raw.into()));
    *response.body_mut() = Body::from(text.to_string());
    response
        .headers_mut()
        .insert(CONTENT_TYPE, HeaderValue::from_static(REFUSAL_TYPE));
    announce_close(&mut response);
    response
}

/// Serves an [`Engine`]: `axum::serve(listener, router)`. The addresses of the clients come from the
/// listener.
#[derive(Clone)]
pub struct Router(Arc<Engine>);

impl From<Engine> for Router {
    fn from(engine: Engine) -> Self {
        Router(Arc::new(engine))
    }
}

impl<L: Listener<Addr = SocketAddr>> Service<IncomingStream<'_, L>> for Router {
    type Response = Connection;
    type Error = Infallible;
    type Future = Ready<Result<Connection, Infallible>>;

    fn poll_ready(&mut self, _context: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, stream: IncomingStream<'_, L>) -> Self::Future {
        ready(Ok(Connection {
            engine: self.0.clone(),
            peer: *stream.remote_addr(),
        }))
    }
}

/// The service for the requests of one connection.
#[derive(Clone)]
pub struct Connection {
    engine: Arc<Engine>,
    peer: SocketAddr,
}

impl Service<Request> for Connection {
    type Response = Response;
    type Error = Infallible;
    type Future = BoxFuture<Result<Response, Infallible>>;

    fn poll_ready(&mut self, _context: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, request: Request) -> Self::Future {
        let answer = self.engine.clone().answer(self.peer, request);
        Box::pin(async move { Ok(answer.await) })
    }
}
