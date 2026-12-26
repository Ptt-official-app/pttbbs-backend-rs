use axum::response::Response;

use super::{ApiRequest, NoParams, process_result};
use crate::pttbbs::bbs::UUserID;

pub async fn options_wrapper(request: ApiRequest) -> Response {
    process_result(&request.context, Ok(NoParams {}), &UUserID::default())
}
