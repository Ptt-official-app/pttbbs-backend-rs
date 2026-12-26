use std::net::ToSocketAddrs;
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tonic::transport::server::TcpIncoming;
use tonic::{Request, Response, Status};

use super::board_ref::Ref;
use super::board_service_server::{self, BoardServiceServer};
use super::*;
use crate::gocompat::error::Result;
use crate::testutil::{block_on, config, serial, spawn};
use crate::utils::grpc::{ERR_CLI_ALREADY_INIT, GrpcConnection, Reply};

/// A boardd that shows in its reply what it has received.
struct FakeBoardd;

#[tonic::async_trait]
impl board_service_server::BoardService for FakeBoardd {
    async fn board(
        &self,
        _: Request<BoardRequest>,
    ) -> std::result::Result<Response<BoardReply>, Status> {
        Err(Status::unimplemented(""))
    }

    async fn list(
        &self,
        _: Request<ListRequest>,
    ) -> std::result::Result<Response<ListReply>, Status> {
        Err(Status::unimplemented(""))
    }

    async fn hotboard(
        &self,
        _: Request<HotboardRequest>,
    ) -> std::result::Result<Response<HotboardReply>, Status> {
        Err(Status::not_found("no 看板 \"x\"\n"))
    }

    async fn content(
        &self,
        request: Request<ContentRequest>,
    ) -> std::result::Result<Response<ContentReply>, Status> {
        let request = request.into_inner();
        let content = match &*request.filename {
            "big" => vec![0; 5_000_000],
            _ => format!("{request:?}").into_bytes(),
        };
        let content = Some(Content {
            content,
            ..Default::default()
        });
        Ok(Response::new(ContentReply { content }))
    }

    async fn search(
        &self,
        _: Request<SearchRequest>,
    ) -> std::result::Result<Response<SearchReply>, Status> {
        Err(Status::unimplemented(""))
    }
}

fn connect(address: &str) -> Arc<dyn BoardService> {
    block_on(async { Arc::new(GrpcConnection::new(address)) })
}

fn start_fake_boardd() -> Arc<dyn BoardService> {
    let listener = block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
    let address = listener.local_addr().unwrap();
    spawn(
        tonic::transport::Server::builder()
            .add_service(BoardServiceServer::new(FakeBoardd))
            .serve_with_incoming(TcpIncoming::from(listener)),
    );
    connect(&address.to_string())
}

fn hotboard(address: &str) -> String {
    let reply = block_on(connect(address).hotboard(HotboardRequest {}, None));
    reply.unwrap_err().to_string()
}

fn list_request(name: &str, include_posts: bool) -> ListRequest {
    ListRequest {
        r#ref: Some(BoardRef {
            r#ref: Some(Ref::Name(name.into())),
        }),
        include_posts,
        ..Default::default()
    }
}

#[test]
fn the_config_loads_like_go() {
    config::assert_loads_like_go("boardd", init_config, config_vars, reset_config_vars);
}

#[test]
fn a_second_init_is_an_error() {
    let _serial = serial();
    let _mock = testinit::set_is_test();
    assert_eq!(init(), Err(ERR_CLI_ALREADY_INIT));
}

#[test]
fn a_call_carries_the_request_and_the_reply() {
    let client = start_fake_boardd();
    let request = ContentRequest {
        board_ref: Some(BoardRef {
            r#ref: Some(Ref::Bid(10)),
        }),
        filename: "M.1.A.測".into(),
        partial_options: Some(PartialOptions {
            offset: 3,
            max_length: -1,
            ..Default::default()
        }),
        ..Default::default()
    };
    let reply = block_on(client.content(request.clone(), None)).unwrap();
    let content = reply.content.unwrap().content;
    assert_eq!(String::from_utf8(content).unwrap(), format!("{request:?}"));
}

/// The texts are those of grpc-go 1.85.1.
#[test]
fn errors_have_the_text_of_go() {
    let client = start_fake_boardd();

    let reply = block_on(client.hotboard(HotboardRequest {}, None));
    let error = "rpc error: code = NotFound desc = no 看板 \"x\"\n";
    assert_eq!(reply.unwrap_err().to_string(), error);

    let big = ContentRequest {
        filename: "big".into(),
        ..Default::default()
    };
    let reply = block_on(client.content(big, None));
    let error = "rpc error: code = ResourceExhausted desc = grpc: received message larger than max (5000010 vs. 4194304)";
    assert_eq!(reply.unwrap_err().to_string(), error);

    // A server of tonic gets the timeout too, and may be the first to end the call.
    let silent = block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
    let client = connect(&silent.local_addr().unwrap().to_string());
    for timeout in [0, 1, 300] {
        let timeout = Some(Duration::from_millis(timeout));
        let reply = block_on(client.list(ListRequest::default(), timeout));
        let error = "rpc error: code = DeadlineExceeded desc = context deadline exceeded";
        assert_eq!(reply.unwrap_err().to_string(), error);
    }

    // The error names the first address of the host, and /etc/hosts may put ::1 before 127.0.0.1.
    let localhost = "localhost:1".to_socket_addrs().unwrap().next().unwrap();
    for (address, dialed) in [
        ("127.0.0.1:1", "127.0.0.1:1"),
        ("localhost:1", &localhost.to_string()),
    ] {
        let error = format!(
            "rpc error: code = Unavailable desc = connection error: desc = \"transport: Error while dialing: dial tcp {dialed}: connect: connection refused\""
        );
        assert_eq!(hotboard(address), error);
    }
}

#[test]
fn an_invalid_address_is_an_error_of_the_call() {
    let unavailable = "rpc error: code = Unavailable desc =";
    for address in ["", "a b:1", "127.0.0.1:99999", "127.0.0.1:x"] {
        let error = format!("{unavailable} invalid target address {address}");
        assert_eq!(hotboard(address), error);
    }
    let error = format!("{unavailable} name resolver error: produced zero addresses");
    assert_eq!(hotboard("nohost.invalid:1"), error);
}

#[test]
fn a_server_that_drops_the_connection_is_unavailable() {
    for answer in [
        "",
        "HTTP/1.1 400 Bad Request\r\n\r\n",
        "\0\0\0\x04\0\0\0\0\0",
    ] {
        let listener = block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let server = spawn(async move {
            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                let _request = stream.read(&mut [0; 1024]).await;
                stream.write_all(answer.as_bytes()).await.ok();
            }
        });
        let error = hotboard(&address);
        server.abort();
        assert!(
            error.starts_with("rpc error: code = Unavailable desc = "),
            "{answer:?}: {error}"
        );
    }
}

#[test]
fn the_mock_answers_like_go() {
    let _serial = serial();
    let _mock = testinit::set_is_test();

    let reply = block_on(cli().hotboard(HotboardRequest {}, None)).unwrap();
    let bids: Vec<u32> = reply.boards.iter().map(|board| board.bid).collect();
    assert_eq!(bids, [10, 1, 8]);

    let list = |name, include_posts| {
        let reply = block_on(cli().list(list_request(name, include_posts), None)).unwrap();
        assert!(reply.bottoms.is_empty());
        reply
            .posts
            .iter()
            .map(|post| post.index)
            .collect::<Vec<_>>()
    };
    assert_eq!(list("WhoAmI", true), [0, 1, 2, 3, 4, 5, 6]);
    assert_eq!(list("WhoAmI", false), [4, 5, 6]);
    assert_eq!(list("SYSOP", true), [7, 8]);
    assert!(list("SYSOP", false).is_empty());

    for (filename, length) in [
        ("M.1608386280.A.BC9", 224),
        ("M.1607202240.A.30D", 11135),
        ("M.1.A.000", 0),
    ] {
        let request = ContentRequest {
            filename: filename.into(),
            ..Default::default()
        };
        let content = block_on(cli().content(request, None))
            .unwrap()
            .content
            .unwrap();
        assert_eq!(content.content.len(), length);
        assert_eq!(
            (content.length, content.total_length),
            (length as i64, length as i64)
        );
    }
}

/// Lets a test answer with whatever it needs.
#[test]
fn a_client_can_be_replaced() {
    struct Failing;
    impl BoardService for Failing {
        fn hotboard(&self, _: HotboardRequest, _: Option<Duration>) -> Reply<'_, HotboardReply> {
            Box::pin(async { Err(ERR_CLI_ALREADY_INIT) })
        }
        fn list(&self, _: ListRequest, _: Option<Duration>) -> Reply<'_, ListReply> {
            unreachable!()
        }
        fn content(&self, _: ContentRequest, _: Option<Duration>) -> Reply<'_, ContentReply> {
            unreachable!()
        }
    }

    let _serial = serial();
    let _mock = testinit::set_is_test();
    let hotboard =
        || -> Result<HotboardReply> { block_on(cli().hotboard(HotboardRequest {}, None)) };
    let failing = replace_cli(Arc::new(Failing));
    assert_eq!(hotboard(), Err(ERR_CLI_ALREADY_INIT));
    drop(failing);
    assert_eq!(hotboard().unwrap().boards.len(), 3);
}
