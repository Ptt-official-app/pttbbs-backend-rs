use std::time::Duration;

use super::mock_testcases::articles;
use super::{ArticleReply, ArticleRequest, ListReply, ListRequest, ManService};
use crate::utils::grpc::Reply;

/// Answers like Go's `MockClientConn`.
pub struct MockClient;

impl ManService for MockClient {
    fn list(&self, _: ListRequest, _: Option<Duration>) -> Reply<'_, ListReply> {
        let entries = articles();
        Box::pin(async {
            Ok(ListReply {
                entries,
                ..Default::default()
            })
        })
    }

    fn article(&self, params: ArticleRequest, _: Option<Duration>) -> Reply<'_, ArticleReply> {
        let content = match &*params.path {
            "M.1608386280.A.BC9" => {
                std::fs::read("tests/fixtures/mand/M.1608386280.A.BC9").unwrap()
            }
            _ => Vec::new(),
        };
        Box::pin(async {
            Ok(ArticleReply {
                content,
                ..Default::default()
            })
        })
    }
}
