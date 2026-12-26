//! The parts of `gin.Context` that the handlers and wrappers use.

use std::convert::Infallible;
use std::sync::{Mutex, PoisonError};

use axum::body::{Body, Bytes, to_bytes};
use axum::extract::{FromRequest, Request};
use axum::http::header::HeaderValue;
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderName};
use axum::response::Response;

use crate::gin::MatchedRoute;
use crate::gocompat::binding::query_unescape;
use crate::gocompat::error::{Error, Result};
use crate::gocompat::gostring::decode_utf8;
use crate::utils::{self, RequestContext};

/// `c.ClientIP()`. The router puts it into the extensions of every request, because only the
/// router knows the peer and the trusted proxies. A request without it is refused.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClientIP(pub String);

/// `Context::default()` is Go's nil: a call that belongs to no request.
#[derive(Debug, Default)]
pub struct Context {
    request: Option<ClientRequest>,
    response_headers: Mutex<HeaderMap>,
}

#[derive(Debug)]
struct ClientRequest {
    parts: Parts,
    context: RequestContext,
}

impl Context {
    pub fn new(parts: Parts) -> Self {
        let client_ip = parts.extensions.get::<ClientIP>().cloned();
        let route = parts.extensions.get::<MatchedRoute>();
        let context = RequestContext {
            client_ip: client_ip.unwrap_or_default().0,
            headers: parts.headers.clone(),
            route: route.map_or_else(String::new, |route| route.full_path.clone()),
        };
        Context {
            request: Some(ClientRequest { parts, context }),
            response_headers: Mutex::default(),
        }
    }

    /// The first argument of `utils::backend_get` and `backend_post`.
    pub fn request(&self) -> Option<&RequestContext> {
        self.request.as_ref().map(|request| &request.context)
    }

    /// Go panics without a request, too.
    fn client_request(&self) -> &ClientRequest {
        let request = self.request.as_ref();
        request.expect("only calls with a request need to know it")
    }

    pub(super) fn parts(&self) -> &Parts {
        &self.client_request().parts
    }

    pub fn is_nil(&self) -> bool {
        self.request.is_none()
    }

    /// `c.ClientIP()`.
    pub fn client_ip(&self) -> &str {
        &self.client_request().context.client_ip
    }

    /// `c.Request.Method`.
    pub fn method(&self) -> &str {
        self.parts().method.as_str()
    }

    /// `c.Request.URL.Path`.
    pub fn path(&self) -> String {
        path_unescape(self.parts().uri.path())
    }

    pub fn raw_query(&self) -> &str {
        self.parts().uri.query().unwrap_or_default()
    }

    /// `c.GetHeader`: the first value, or an empty string.
    pub fn header(&self, name: &str) -> String {
        let value = self.parts().headers.get(name);
        value.map_or_else(String::new, |value| decode_utf8(value.as_bytes()))
    }

    pub fn cookie(&self, name: &str) -> String {
        utils::get_cookie(&self.client_request().context, name)
    }

    pub fn access_token(&self) -> String {
        utils::get_access_token(&self.client_request().context)
    }

    /// `c.Params`: the names in the route with their values. That of `*name` is the rest of the path
    /// with the slash before it.
    pub(super) fn path_params(&self) -> Vec<(String, String)> {
        let route = self.parts().extensions.get::<MatchedRoute>();
        route.map_or_else(Vec::new, |route| route.params.clone())
    }

    /// Adds a header to the response of the handler.
    pub(super) fn add_response_header(&self, name: HeaderName, value: HeaderValue) {
        let headers = self.response_headers.lock();
        let mut headers = headers.unwrap_or_else(PoisonError::into_inner);
        headers.append(name, value);
    }

    /// Moves the headers of the handler to its response.
    pub(super) fn write_headers(&self, response: &mut Response) {
        let headers = self.response_headers.lock();
        let mut headers = headers.unwrap_or_else(PoisonError::into_inner);
        for (name, value) in &*headers {
            response.headers_mut().append(name, value.clone());
        }
        headers.clear();
    }
}

/// Unlike in a query, a plus sign stays one.
fn path_unescape(path: &str) -> String {
    query_unescape(path.replace('+', "%2B").as_bytes()).unwrap_or_else(|_| path.to_string())
}

/// The argument of every wrapper. axum makes it, so a wrapper can be the handler of a route.
#[derive(Debug)]
pub struct ApiRequest {
    pub context: Context,
    body: Body,
}

impl ApiRequest {
    pub fn new(request: Request) -> Self {
        let (parts, body) = request.into_parts();
        ApiRequest {
            context: Context::new(parts),
            body,
        }
    }

    /// The request as it came, unless its body has been read.
    pub(super) fn into_request(self) -> Request {
        let request = self.context.request;
        let request = request.expect("an ApiRequest always has a request");
        Request::from_parts(request.parts, self.body)
    }

    pub(super) fn take_body(&mut self) -> Body {
        std::mem::take(&mut self.body)
    }

    pub(super) async fn read_body(&mut self) -> Result<Bytes> {
        let body = to_bytes(self.take_body(), usize::MAX).await;
        body.map_err(Error::from_display)
    }
}

impl<S: Send + Sync> FromRequest<S> for ApiRequest {
    type Rejection = Infallible;

    async fn from_request(request: Request, _state: &S) -> std::result::Result<Self, Infallible> {
        Ok(ApiRequest::new(request))
    }
}
