use std::time::Duration;

use super::METRICS;

/// Labels go-pttbbs calls that got no HTTP response (connection refused, timeout, ...).
pub const CODE_ERROR: &str = "error";

/// Records one HTTP call to go-pttbbs.
///
/// `route` is the route template of the incoming request that triggered the call (see
/// [`route_label`](super::route_label)). `status_code <= 0` means no response was received.
pub fn observe_go_pttbbs(route: &str, method: &str, status_code: isize, duration: Duration) {
    let code = if status_code > 0 {
        status_code.to_string()
    } else {
        CODE_ERROR.to_string()
    };

    METRICS
        .gopttbbs_requests_total
        .with_label_values(&[route, method, &code])
        .inc();
    METRICS
        .gopttbbs_request_duration
        .with_label_values(&[route, method])
        .observe(duration.as_secs_f64());
}
