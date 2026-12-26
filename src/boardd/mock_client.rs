use std::time::Duration;

use super::board_ref::Ref;
use super::mock_testcases::{hot_boards, sysop_articles, who_am_i_articles};
use super::{
    BoardService, Content, ContentReply, ContentRequest, HotboardReply, HotboardRequest, ListReply,
    ListRequest,
};
use crate::utils::grpc::Reply;

/// Answers like Go's `MockClientConn`.
pub struct MockClient;

impl BoardService for MockClient {
    fn hotboard(&self, _: HotboardRequest, _: Option<Duration>) -> Reply<'_, HotboardReply> {
        let boards = hot_boards();
        Box::pin(async { Ok(HotboardReply { boards }) })
    }

    fn list(&self, params: ListRequest, _: Option<Duration>) -> Reply<'_, ListReply> {
        let Some(Ref::Name(name)) = params.r#ref.and_then(|board| board.r#ref) else {
            panic!("the mock needs the name of the board, as in Go");
        };
        let posts = match (&*name, params.include_posts) {
            ("WhoAmI", true) => who_am_i_articles(),
            ("WhoAmI", false) => who_am_i_articles().split_off(4),
            ("SYSOP", true) => sysop_articles(),
            _ => Vec::new(),
        };
        let bottoms = Vec::new();
        Box::pin(async { Ok(ListReply { posts, bottoms }) })
    }

    fn content(&self, params: ContentRequest, _: Option<Duration>) -> Reply<'_, ContentReply> {
        let content = match &*params.filename {
            "M.1607937174.A.081" | "M.1608386280.A.BC9" | "M.1608388506.A.85D"
            | "M.1584665022.A.ED0" | "M.1607202240.A.30D" => {
                std::fs::read(format!("tests/fixtures/boardd/{}", params.filename)).unwrap()
            }
            _ => Vec::new(),
        };
        let length = content.len() as i64;
        let content = Content {
            content,
            length,
            total_length: length,
            ..Default::default()
        };
        Box::pin(async {
            Ok(ContentReply {
                content: Some(content),
            })
        })
    }
}
