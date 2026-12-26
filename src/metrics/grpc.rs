use std::future::Future;
use std::time::Instant;

use tonic::{Code, Status};

use super::METRICS;

/// Records count and latency of a unary gRPC call. `method` is the full name, `/package.Service/Method`.
pub async fn unary_client_interceptor<T>(
    method: &str,
    call: impl Future<Output = Result<T, Status>>,
) -> Result<T, Status> {
    let start = Instant::now();
    let result = call.await;

    let code = result.as_ref().map_or_else(Status::code, |_| Code::Ok);
    METRICS
        .grpc_client_requests_total
        .with_label_values(&[method, code_string(code)])
        .inc();
    METRICS
        .grpc_client_request_duration
        .with_label_values(&[method])
        .observe(start.elapsed().as_secs_f64());

    result
}

/// `codes.Code.String()`.
pub fn code_string(code: Code) -> &'static str {
    match code {
        Code::Ok => "OK",
        Code::Cancelled => "Canceled",
        Code::Unknown => "Unknown",
        Code::InvalidArgument => "InvalidArgument",
        Code::DeadlineExceeded => "DeadlineExceeded",
        Code::NotFound => "NotFound",
        Code::AlreadyExists => "AlreadyExists",
        Code::PermissionDenied => "PermissionDenied",
        Code::ResourceExhausted => "ResourceExhausted",
        Code::FailedPrecondition => "FailedPrecondition",
        Code::Aborted => "Aborted",
        Code::OutOfRange => "OutOfRange",
        Code::Unimplemented => "Unimplemented",
        Code::Internal => "Internal",
        Code::Unavailable => "Unavailable",
        Code::DataLoss => "DataLoss",
        Code::Unauthenticated => "Unauthenticated",
    }
}
