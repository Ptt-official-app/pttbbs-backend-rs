use std::time::Instant;

use axum::http::Method;
use axum::response::Response;

use super::METRICS;

/// Labels requests that matched no registered route (served by NoRoute), so raw paths never
/// become label values.
pub const ROUTE_NO_ROUTE: &str = "NoRoute";
/// Labels calls made outside any HTTP request (cron, queue).
pub const ROUTE_NONE: &str = "none";
/// Labels requests with a non-standard method.
pub const METHOD_OTHER: &str = "OTHER";

/// Returns `method` if it is a standard HTTP method, otherwise [`METHOD_OTHER`].
///
/// Requests with any method token reach NoRoute, so a client could otherwise create unbounded
/// label values (series) just by sending made-up methods.
pub fn method_label(method: &str) -> &str {
    match method {
        "GET" | "HEAD" | "POST" | "PUT" | "PATCH" | "DELETE" | "CONNECT" | "OPTIONS" | "TRACE" => {
            method
        }
        _ => METHOD_OTHER,
    }
}

/// The label of a route template (`gin::MatchedRoute::full_path`), never the raw path, to keep label
/// cardinality bounded. `None` is a call outside any request, and an empty template is NoRoute.
pub fn route_label(route: Option<&str>) -> &str {
    match route {
        None => ROUTE_NONE,
        Some("") => ROUTE_NO_ROUTE,
        Some(route) => route,
    }
}

/// Also decremented when the future of the request is dropped before its end.
struct InFlight;

impl InFlight {
    fn start() -> Self {
        METRICS.http_requests_in_flight.inc();
        InFlight
    }
}

impl Drop for InFlight {
    fn drop(&mut self) {
        METRICS.http_requests_in_flight.dec();
    }
}

/// Records request count, latency and in-flight requests. `full_path` is the template of the route,
/// or empty when none matched.
///
/// `next` is the rest of the request, with what turns panics into responses, so that they are
/// counted as 500.
pub async fn gin_middleware(
    method: &Method,
    full_path: &str,
    next: impl Future<Output = Response>,
) -> Response {
    let start = Instant::now();
    let _in_flight = InFlight::start();

    let response = next.await;

    let route = route_label(Some(full_path));
    let method = method_label(method.as_str());
    METRICS
        .http_requests_total
        .with_label_values(&[method, route, response.status().as_str()])
        .inc();
    METRICS
        .http_request_duration
        .with_label_values(&[method, route])
        .observe(start.elapsed().as_secs_f64());
    response
}
