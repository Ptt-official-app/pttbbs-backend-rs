use std::sync::LazyLock;

use prometheus::core::Collector;
use prometheus::{
    CounterVec, DEFAULT_BUCKETS, Gauge, GaugeVec, HistogramOpts, HistogramVec, Opts, Registry,
};

use super::process::ProcessCollector;

const NAMESPACE: &str = "pttbbs_backend";

/// Every metric of the process. A dedicated registry keeps metrics from imported libraries out
/// unless they are explicitly registered.
pub struct Metrics {
    pub registry: Registry,
    pub(super) build_info: GaugeVec,
    pub(super) http_requests_total: CounterVec,
    pub(super) http_request_duration: HistogramVec,
    pub(super) http_requests_in_flight: Gauge,
    pub(super) grpc_client_requests_total: CounterVec,
    pub(super) grpc_client_request_duration: HistogramVec,
    pub(super) gopttbbs_requests_total: CounterVec,
    pub(super) gopttbbs_request_duration: HistogramVec,
}

pub static METRICS: LazyLock<Metrics> = LazyLock::new(Metrics::new);

impl Metrics {
    fn new() -> Self {
        let registry = Registry::new();
        register(&registry, ProcessCollector::new());

        let http = |name, help| opts("http", name, help);
        let grpc = |name, help| opts("grpc_client", name, help);
        let gopttbbs = |name, help| opts("gopttbbs", name, help);

        Metrics {
            build_info: register(
                &registry,
                constant(GaugeVec::new(
                    Opts::new("build_info", "Build information. Always 1.").namespace(NAMESPACE),
                    &["version", "git_version"],
                )),
            ),
            http_requests_total: register(
                &registry,
                constant(CounterVec::new(
                    http(
                        "requests_total",
                        "Number of HTTP requests served, by method, route template and status code.",
                    ),
                    &["method", "route", "code"],
                )),
            ),
            http_request_duration: register(
                &registry,
                histogram(
                    http(
                        "request_duration_seconds",
                        "Latency of HTTP requests served, by method and route template.",
                    ),
                    &["method", "route"],
                ),
            ),
            http_requests_in_flight: register(
                &registry,
                constant(Gauge::with_opts(http(
                    "requests_in_flight",
                    "Number of HTTP requests currently being served.",
                ))),
            ),
            grpc_client_requests_total: register(
                &registry,
                constant(CounterVec::new(
                    grpc(
                        "requests_total",
                        "Number of unary gRPC calls to boardd / mand, by full method and gRPC status code.",
                    ),
                    &["method", "code"],
                )),
            ),
            grpc_client_request_duration: register(
                &registry,
                histogram(
                    grpc(
                        "request_duration_seconds",
                        "Latency of unary gRPC calls to boardd / mand, by full method.",
                    ),
                    &["method"],
                ),
            ),
            gopttbbs_requests_total: register(
                &registry,
                constant(CounterVec::new(
                    gopttbbs(
                        "requests_total",
                        "Number of HTTP calls to go-pttbbs, by calling route, method and status code (\"error\" if no response).",
                    ),
                    &["route", "method", "code"],
                )),
            ),
            gopttbbs_request_duration: register(
                &registry,
                histogram(
                    gopttbbs(
                        "request_duration_seconds",
                        "Latency of HTTP calls to go-pttbbs, by calling route and method.",
                    ),
                    &["route", "method"],
                ),
            ),
            registry,
        }
    }
}

fn opts(subsystem: &str, name: &str, help: &str) -> Opts {
    Opts::new(name, help)
        .namespace(NAMESPACE)
        .subsystem(subsystem)
}

fn histogram(common: Opts, labels: &[&str]) -> HistogramVec {
    let opts = HistogramOpts::from(common).buckets(DEFAULT_BUCKETS.to_vec());
    constant(HistogramVec::new(opts, labels))
}

/// The descriptions are constants, so creating a metric can only fail in every run.
fn constant<T>(metric: prometheus::Result<T>) -> T {
    metric.expect("the description of the metric is valid")
}

fn register<C: Collector + Clone + 'static>(registry: &Registry, collector: C) -> C {
    constant(registry.register(Box::new(collector.clone())));
    collector
}

/// Exports the build version as `pttbbs_backend_build_info`.
pub fn set_build_info(version: &str, git_version: &str) {
    METRICS.build_info.reset();
    METRICS
        .build_info
        .with_label_values(&[version, git_version])
        .set(1.0);
}
