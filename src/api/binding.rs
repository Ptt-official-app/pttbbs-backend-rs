//! `c.ShouldBind*`. A failed binding leaves the values that it has already set.

use axum::body::Body;
use axum::http::Request;

use super::{ApiRequest, ApiResult, Context, OrFail};
use crate::gocompat::error::Error;
use crate::gocompat::{GoValue, binding, json};
use crate::oidcop::op::form::FormRequest;

impl ApiRequest {
    pub(super) async fn bind_json(&mut self, params: &mut (dyn GoValue + Send)) -> ApiResult<()> {
        let body = self.read_body().await.or_fail(400)?;
        binding::bind_json(&body, params)
            .map_err(Error::from_display)
            .or_fail(400)
    }

    /// Accepts forms, too. The form does not get what the JSON decoder has already read, which is
    /// at least the start of the body.
    pub(super) async fn bind_json_or_form(
        &mut self,
        params: &mut (dyn GoValue + Send),
    ) -> ApiResult<()> {
        let body = self.read_body().await.or_fail(400)?;
        if binding::bind_json(&body, params).is_ok() {
            return Ok(());
        }
        let rest = body.slice(json::stream_read_length(&body)..);
        self.context.bind_form(rest.into(), params).await
    }

    pub(super) async fn bind_form(&mut self, params: &mut (dyn GoValue + Send)) -> ApiResult<()> {
        let body = self.take_body();
        self.context.bind_form(body, params).await
    }
}

impl Context {
    async fn bind_form(&self, body: Body, params: &mut (dyn GoValue + Send)) -> ApiResult<()> {
        let mut request = Request::new(body);
        let parts = self.parts();
        *request.method_mut() = parts.method.clone();
        *request.uri_mut() = parts.uri.clone();
        *request.headers_mut() = parts.headers.clone();
        let form = FormRequest::read(request).await;
        let form = form.parse_strictly().or_fail(400)?;
        binding::bind_form_values(&form, params)
            .map_err(Error::from_display)
            .or_fail(400)
    }

    pub(super) fn bind_query(&self, params: &mut dyn GoValue) -> ApiResult<()> {
        binding::bind_query(self.raw_query(), params)
            .map_err(Error::from_display)
            .or_fail(400)
    }

    pub(super) fn bind_uri(&self, path: &mut dyn GoValue) -> ApiResult<()> {
        let values = self.path_params();
        let values = values.iter().map(|(name, value)| (&**name, &**value));
        binding::bind_uri(values, path)
            .map_err(Error::from_display)
            .or_fail(400)
    }
}
