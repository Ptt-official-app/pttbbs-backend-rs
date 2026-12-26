use std::time::Duration;

use tonic::transport::Channel;

use super::board_service_client::BoardServiceClient;
use super::{ContentReply, ContentRequest, HotboardReply, HotboardRequest, ListReply, ListRequest};
use crate::utils::grpc::{GrpcConnection, Reply};

/// The methods of boardd that the backend calls, Go's `BoardServiceClient`. `timeout` is the deadline of
/// the Go context, if it has one.
pub trait BoardService: Send + Sync {
    fn hotboard(
        &self,
        params: HotboardRequest,
        timeout: Option<Duration>,
    ) -> Reply<'_, HotboardReply>;
    fn list(&self, params: ListRequest, timeout: Option<Duration>) -> Reply<'_, ListReply>;
    fn content(&self, params: ContentRequest, timeout: Option<Duration>)
    -> Reply<'_, ContentReply>;
}

impl BoardService for GrpcConnection {
    fn hotboard(
        &self,
        params: HotboardRequest,
        timeout: Option<Duration>,
    ) -> Reply<'_, HotboardReply> {
        const METHOD: &str = "/pttbbs.api.BoardService/Hotboard";
        Box::pin(
            self.call(METHOD, params, timeout, async |channel, request| {
                client(channel).hotboard(request).await
            }),
        )
    }

    fn list(&self, params: ListRequest, timeout: Option<Duration>) -> Reply<'_, ListReply> {
        const METHOD: &str = "/pttbbs.api.BoardService/List";
        Box::pin(
            self.call(METHOD, params, timeout, async |channel, request| {
                client(channel).list(request).await
            }),
        )
    }

    fn content(
        &self,
        params: ContentRequest,
        timeout: Option<Duration>,
    ) -> Reply<'_, ContentReply> {
        const METHOD: &str = "/pttbbs.api.BoardService/Content";
        Box::pin(
            self.call(METHOD, params, timeout, async |channel, request| {
                client(channel).content(request).await
            }),
        )
    }
}

fn client(channel: Channel) -> BoardServiceClient<Channel> {
    BoardServiceClient::new(channel)
}
