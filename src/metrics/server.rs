use std::collections::HashSet;
use std::sync::LazyLock;
use std::time::Duration;

use axum::Router;
use axum::extract::RawQuery;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::any;
use prometheus::{CounterVec, Encoder, Opts, TextEncoder};

use super::METRICS;
use crate::gocompat::binding::parse_query;

pub const METRICS_R: &str = "/metrics";

/// `ReadHeaderTimeout` and `ReadTimeout` of `NewServer`.
pub const READ_TIMEOUT: Duration = Duration::from_secs(10);

/// `promhttp` adds this one to the registry it serves.
static HANDLER_ERRORS_TOTAL: LazyLock<CounterVec> = LazyLock::new(|| {
    let valid = "the description of the metric is valid";
    let errors = CounterVec::new(
        Opts::new(
            "promhttp_metric_handler_errors_total",
            "Total number of internal errors encountered by the promhttp metric handler.",
        ),
        &["cause"],
    )
    .expect(valid);
    errors.with_label_values(&["gathering"]);
    errors.with_label_values(&["encoding"]);
    METRICS
        .registry
        .register(Box::new(errors.clone()))
        .expect(valid);
    errors
});

/// Serves the registry in the Prometheus text format.
async fn handler(RawQuery(query): RawQuery) -> Response {
    let errors = &*HANDLER_ERRORS_TOTAL;
    let mut families = METRICS.registry.gather();

    let (query, _) = parse_query(query.unwrap_or_default().as_bytes());
    if let Some(names) = query.get("name[]") {
        let names: HashSet<&str> = names.iter().map(String::as_str).collect();
        families.retain(|family| names.contains(family.name()));
    }

    let mut body = Vec::new();
    if let Err(error) = TextEncoder::new().encode(&families, &mut body) {
        errors.with_label_values(&["encoding"]).inc();
        let text = format!("An error has occurred while serving metrics:\n\n{error}\n");
        return (StatusCode::INTERNAL_SERVER_ERROR, text).into_response();
    }
    let headers = [
        (
            header::CONTENT_TYPE,
            HeaderValue::from_static(
                "text/plain; version=0.0.4; charset=utf-8; escaping=underscores",
            ),
        ),
        (header::VARY, HeaderValue::from_static("Accept")),
    ];
    (headers, body).into_response()
}

/// The routes of the metrics server: only [`METRICS_R`]. It is meant to listen on an internal-only
/// address, separate from the public API.
pub fn router() -> Router {
    // `http.Error` of the Go mux.
    let not_found = (
        StatusCode::NOT_FOUND,
        [
            (header::CONTENT_TYPE, "text/plain; charset=utf-8"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        "404 page not found\n",
    );
    Router::new()
        .route(METRICS_R, any(handler))
        .fallback(move || async move { not_found })
}

#[cfg(test)]
mod tests {
    use std::net::SocketAddr;

    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};
    use tokio::sync::watch;

    use super::*;
    use crate::gin::server::{Timeouts, serve};
    use crate::testutil::block_on;

    async fn start(timeout: Duration) -> SocketAddr {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let timeouts = Timeouts {
            read: timeout,
            shutdown: Duration::ZERO,
        };
        tokio::spawn(async move {
            let (_running, shutdown) = watch::channel(false);
            serve(listener, router(), timeouts, shutdown).await
        });
        address
    }

    #[test]
    fn a_connection_that_sends_no_complete_request_is_closed() {
        block_on(async {
            let address = start(Duration::from_millis(200)).await;
            let mut stream = TcpStream::connect(address).await.unwrap();
            stream.write_all(b"GET /metrics HT").await.unwrap();
            let mut response = Vec::new();
            let closed = stream.read_to_end(&mut response);
            let closed = tokio::time::timeout(Duration::from_secs(5), closed).await;
            assert!(closed.is_ok(), "the connection is still open");
        });
    }

    #[test]
    fn other_paths_are_not_found() {
        block_on(async {
            let address = start(READ_TIMEOUT).await;
            let response = reqwest::get(format!("http://{address}/")).await.unwrap();
            assert_eq!(response.status(), 404);
            assert_eq!(response.text().await.unwrap(), "404 page not found\n");
        });
    }

    #[test]
    fn metrics_are_filtered_by_name() {
        block_on(async {
            let address = start(READ_TIMEOUT).await;
            let url = format!(
                "http://{address}/metrics?name[]=promhttp_metric_handler_errors_total&name[]=x"
            );
            let response = reqwest::get(url).await.unwrap();
            // From promhttp of client_golang 1.25.0.
            assert_eq!(
                response.headers()["content-type"],
                "text/plain; version=0.0.4; charset=utf-8; escaping=underscores"
            );
            let body = response.text().await.unwrap();
            assert!(body.contains("{cause=\"gathering\"}"), "{body}");
            assert!(!body.contains("process_"), "{body}");
        });
    }
}
