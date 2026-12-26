use std::time::Duration;

use tokio::net::TcpListener;
use tonic::transport::server::TcpIncoming;
use tonic::{Request, Response, Status};

use super::man_service_server::{self, ManServiceServer};
use super::*;
use crate::testutil::{block_on, config, serial, spawn};
use crate::utils::grpc::GrpcConnection;

/// A mand that shows in its reply what it has received.
struct FakeMand;

#[tonic::async_trait]
impl man_service_server::ManService for FakeMand {
    async fn list(
        &self,
        request: Request<ListRequest>,
    ) -> std::result::Result<Response<ListReply>, Status> {
        let timeout = request.metadata().get("grpc-timeout");
        let timeout = timeout
            .map_or("none", |timeout| timeout.to_str().unwrap())
            .to_string();
        let request = request.into_inner();
        let entry = Entry {
            board_name: request.board_name,
            path: request.path,
            title: timeout,
            is_dir: true,
        };
        Ok(Response::new(ListReply {
            is_success: true,
            entries: vec![entry],
        }))
    }

    async fn article(
        &self,
        _: Request<ArticleRequest>,
    ) -> std::result::Result<Response<ArticleReply>, Status> {
        Err(Status::permission_denied("no"))
    }
}

#[test]
fn the_config_loads_like_go() {
    config::assert_loads_like_go("mand", init_config, config_vars, reset_config_vars);
}

#[test]
fn a_call_carries_the_request_the_timeout_and_the_reply() {
    let listener = block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
    let address = listener.local_addr().unwrap();
    spawn(
        tonic::transport::Server::builder()
            .add_service(ManServiceServer::new(FakeMand))
            .serve_with_incoming(TcpIncoming::from(listener)),
    );
    block_on(async {
        let client = GrpcConnection::new(&address.to_string());
        for (timeout, sent) in [(None, "none"), (Some(Duration::from_secs(10)), "10000000u")] {
            let request = ListRequest {
                board_name: "WhoAmI".into(),
                path: "D1/測".into(),
            };
            let reply = client.list(request, timeout).await.unwrap();
            assert!(reply.is_success);
            let entry = &reply.entries[0];
            assert_eq!(
                (&*entry.board_name, &*entry.path, &*entry.title),
                ("WhoAmI", "D1/測", sent)
            );
        }
        let error = client
            .article(ArticleRequest::default(), None)
            .await
            .unwrap_err();
        assert_eq!(
            error.to_string(),
            "rpc error: code = PermissionDenied desc = no"
        );
    });
}

#[test]
fn the_mock_answers_like_go() {
    let _serial = serial();
    let _mock = testinit::set_is_test();

    let reply = block_on(cli().list(ListRequest::default(), None)).unwrap();
    assert_eq!(reply.entries.len(), 9);
    assert!(
        reply
            .entries
            .iter()
            .all(|entry| entry.board_name == "WhoAmI" && !entry.is_dir)
    );
    assert_eq!(reply.entries[8].path, "M.1234567892.A.123");

    for (path, length) in [("M.1608386280.A.BC9", 224), ("M.1.A.000", 0)] {
        let request = ArticleRequest {
            path: path.into(),
            ..Default::default()
        };
        let reply = block_on(cli().article(request, None)).unwrap();
        assert_eq!(reply.content.len(), length);
    }
}
