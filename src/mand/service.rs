use std::time::Duration;

use tonic::transport::Channel;

use super::man_service_client::ManServiceClient;
use super::{ArticleReply, ArticleRequest, ListReply, ListRequest};
use crate::utils::grpc::{GrpcConnection, Reply};

/// The methods of mand that the backend calls, Go's `ManServiceClient`. `timeout` is the deadline of
/// the Go context, if it has one.
pub trait ManService: Send + Sync {
    fn list(&self, params: ListRequest, timeout: Option<Duration>) -> Reply<'_, ListReply>;
    fn article(&self, params: ArticleRequest, timeout: Option<Duration>)
    -> Reply<'_, ArticleReply>;
}

impl ManService for GrpcConnection {
    fn list(&self, params: ListRequest, timeout: Option<Duration>) -> Reply<'_, ListReply> {
        const METHOD: &str = "/pttbbs.man.ManService/List";
        Box::pin(
            self.call(METHOD, params, timeout, async |channel, request| {
                client(channel).list(request).await
            }),
        )
    }

    fn article(
        &self,
        params: ArticleRequest,
        timeout: Option<Duration>,
    ) -> Reply<'_, ArticleReply> {
        const METHOD: &str = "/pttbbs.man.ManService/Article";
        Box::pin(
            self.call(METHOD, params, timeout, async |channel, request| {
                client(channel).article(request).await
            }),
        )
    }
}

fn client(channel: Channel) -> ManServiceClient<Channel> {
    ManServiceClient::new(channel)
}
