//! Runs the programs `mandloadmanarticles` and `boarddreadcontent` against servers that answer like
//! mand and boardd.

mod common;

use std::fs;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

use mongodb::bson::{Document, doc};
use pttbbs_backend::boardd::board_service_server::{BoardService, BoardServiceServer};
use pttbbs_backend::boardd::{self, board_ref};
use pttbbs_backend::mand::man_service_server::{ManService, ManServiceServer};
use pttbbs_backend::mand::{self, Entry};
use tokio::net::TcpListener;
use tokio::runtime::Runtime;
use tonic::transport::server::{Router, Server, TcpIncoming};
use tonic::{Request, Response, Status};

use common::{TABLE_CONFIG, WorkDir, assert_contains, empty_database, mongo_dbname};

const BACKEND: &str = env!("CARGO_BIN_EXE_pttbbs-backend");
const MAND: &str = env!("CARGO_BIN_EXE_mandloadmanarticles");
const BOARDD: &str = env!("CARGO_BIN_EXE_boarddreadcontent");

/// Keeps the last request and whether it had a deadline.
struct Fake<Q, A> {
    answer: Result<A, Status>,
    received: Arc<Mutex<Option<(Q, bool)>>>,
}

impl<Q, A: Clone> Fake<Q, A> {
    fn answer(&self, request: Request<Q>) -> Result<Response<A>, Status> {
        let has_deadline = request.metadata().contains_key("grpc-timeout");
        *self.received.lock().unwrap() = Some((request.into_inner(), has_deadline));
        self.answer.clone().map(Response::new)
    }
}

#[tonic::async_trait]
impl ManService for Fake<mand::ListRequest, mand::ListReply> {
    async fn list(
        &self,
        request: Request<mand::ListRequest>,
    ) -> Result<Response<mand::ListReply>, Status> {
        self.answer(request)
    }

    async fn article(
        &self,
        _: Request<mand::ArticleRequest>,
    ) -> Result<Response<mand::ArticleReply>, Status> {
        Err(Status::unimplemented("article"))
    }
}

#[tonic::async_trait]
impl BoardService for Fake<boardd::ContentRequest, boardd::ContentReply> {
    async fn content(
        &self,
        request: Request<boardd::ContentRequest>,
    ) -> Result<Response<boardd::ContentReply>, Status> {
        self.answer(request)
    }

    async fn board(
        &self,
        _: Request<boardd::BoardRequest>,
    ) -> Result<Response<boardd::BoardReply>, Status> {
        Err(Status::unimplemented("board"))
    }

    async fn hotboard(
        &self,
        _: Request<boardd::HotboardRequest>,
    ) -> Result<Response<boardd::HotboardReply>, Status> {
        Err(Status::unimplemented("hotboard"))
    }

    async fn list(
        &self,
        _: Request<boardd::ListRequest>,
    ) -> Result<Response<boardd::ListReply>, Status> {
        Err(Status::unimplemented("list"))
    }

    async fn search(
        &self,
        _: Request<boardd::SearchRequest>,
    ) -> Result<Response<boardd::SearchReply>, Status> {
        Err(Status::unimplemented("search"))
    }
}

/// Returns `host:port`. The server ends with the runtime.
fn serve(runtime: &Runtime, router: Router) -> String {
    let listener = runtime.block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
    let address = listener.local_addr().unwrap().to_string();
    runtime.spawn(router.serve_with_incoming(TcpIncoming::from(listener)));
    address
}

struct Output {
    status: Option<i32>,
    stdout: Vec<u8>,
    stderr: String,
}

impl WorkDir {
    fn run(&self, program: &str, args: &[&str]) -> Output {
        self.run_into(Stdio::piped(), program, args)
    }

    fn run_into(&self, stdout: Stdio, program: &str, args: &[&str]) -> Output {
        let output = Command::new(program)
            .args(args)
            .current_dir(&self.0)
            .stdout(stdout)
            .output()
            .unwrap();
        Output {
            status: output.status.code(),
            stdout: output.stdout,
            stderr: String::from_utf8(output.stderr).unwrap(),
        }
    }
}

type ManRun = (Output, Option<(mand::ListRequest, bool)>);

fn run_mand(name: &str, answer: Result<Vec<Entry>, Status>, args: &[&str]) -> ManRun {
    let received = Arc::default();
    let fake = Fake {
        answer: answer.map(|entries| mand::ListReply {
            is_success: true,
            entries,
        }),
        received: Arc::clone(&received),
    };
    let runtime = Runtime::new().unwrap();
    let service = ManServiceServer::new(fake);
    let address = serve(&runtime, Server::builder().add_service(service));
    let config = format!("[pttbbs-backend:mand]\nGRPC_HOST = {address}\n");
    let output = WorkDir::new(name, &config).run(MAND, args);
    (output, received.lock().unwrap().take())
}

/// Redis is not reachable, because the program only needs MongoDB to start.
fn boardd_config(address: &str) -> String {
    format!(
        "[pttbbs-backend:schema]\nMONGO_HOST = 127.0.0.1\nMONGO_DBNAME = {}\n\
         REDIS_HOST = 127.0.0.1:1\n[pttbbs-backend:boardd]\nGRPC_HOST = {address}\n",
        mongo_dbname()
    )
}

type ContentRun = (Output, Option<(boardd::ContentRequest, bool)>);

fn run_boardd(name: &str, answer: Result<boardd::Content, Status>, args: &[&str]) -> ContentRun {
    let received = Arc::default();
    let fake = Fake {
        answer: answer.map(|content| boardd::ContentReply {
            content: Some(content),
        }),
        received: Arc::clone(&received),
    };
    let runtime = Runtime::new().unwrap();
    let service = BoardServiceServer::new(fake);
    let address = serve(&runtime, Server::builder().add_service(service));
    let output = WorkDir::new(name, &boardd_config(&address)).run(BOARDD, args);
    (output, received.lock().unwrap().take())
}

fn entry(board_name: &str, path: &str, title: &str, is_dir: bool) -> Entry {
    Entry {
        board_name: board_name.into(),
        path: path.into(),
        title: title.into(),
        is_dir,
    }
}

#[test]
fn the_entries_of_the_digest_are_printed() {
    let entries = vec![
        entry("WhoAmI", "M.1.A.001", "[心得] 測試～😀", false),
        entry(
            "WhoAmI",
            "D1",
            "a \"b\" 'c' \\d\n\r\t\0\u{1f}\u{7f}\u{85}\u{a0}\u{2028}",
            true,
        ),
        entry("", "", "", true),
        entry("", "", "", false),
        entry("WhoAmI", "", "", false),
    ];
    let args = ["-ini", "test.ini", "-brdname", "WhoAmI", "-path", "D1/測"];
    let (output, received) = run_mand("entries", Ok(entries), &args);
    let expected = concat!(
        "=====begin=====\n",
        r#"(0/5) board_name:"WhoAmI" path:"M.1.A.001" title:"[心得] 測試～😀""#,
        r#"(1/5) board_name:"WhoAmI" path:"D1" title:"a \"b\" 'c' \\d\n\r\t\x00\x1f\x7f\u0085"#,
        "\u{a0}\u{2028}\" is_dir:true",
        "(2/5) is_dir:true",
        "(3/5) ",
        "(4/5) board_name:\"WhoAmI\"",
        "====end=====\n",
    );
    assert_eq!(String::from_utf8(output.stdout).unwrap(), expected);
    assert_eq!(output.status, Some(0), "{}", output.stderr);
    assert_contains(&output.stderr, "brdname: WhoAmI path: D1/測");

    let request = mand::ListRequest {
        board_name: "WhoAmI".into(),
        path: "D1/測".into(),
    };
    assert_eq!(received, Some((request, false)));
}

#[test]
fn an_empty_directory_has_no_entries() {
    let (output, received) = run_mand("no-entries", Ok(vec![]), &["-ini=test.ini"]);
    assert_eq!(output.stdout, b"=====begin=====\n====end=====\n");
    assert_eq!(output.status, Some(0), "{}", output.stderr);
    assert_eq!(received, Some((mand::ListRequest::default(), false)));
}

#[test]
fn a_failed_request_is_logged_and_the_status_is_0() {
    let runtime = Runtime::new().unwrap();
    let _database = empty_database(&runtime);
    let error = || Status::not_found("no such thing");
    let expected = "unable to get content: e: rpc error: code = NotFound desc = no such thing";

    let (output, _) = run_mand("mand-error", Err(error()), &["-ini", "test.ini"]);
    assert_eq!((output.status, &*output.stdout), (Some(0), &b""[..]));
    assert_contains(&output.stderr, expected);

    let args = ["-ini", "test.ini", "-file", "WhoAmI/M.1.A.001"];
    let (output, _) = run_boardd("boardd-error", Err(error()), &args);
    assert_eq!((output.status, &*output.stdout), (Some(0), &b""[..]));
    assert_contains(&output.stderr, expected);
}

#[test]
fn the_bytes_of_an_article_are_printed_unchanged() {
    let runtime = Runtime::new().unwrap();
    let (_guard, database) = empty_database(&runtime);

    // Big5, the start of a character without its end, a NUL, and no newline at the end.
    let article = b"\xa7@\xaa\xcc: SYSOP\r\n\x1b[1;31m\xb4\xfa\xb8\xd5\x1b[m\n\0\xff\xa4";
    let content = boardd::Content {
        content: article.to_vec(),
        consistency_token: "123-45".into(),
        offset: 1,
        length: 2,
        total_length: 3,
    };
    let file = "WhoAmI/M.1.A.001/ignored";
    let args = ["-file", file, "-ini", "test.ini"];
    let (output, received) = run_boardd("content", Ok(content), &args);
    let expected = [b"=====begin=====\n", &article[..], b"====end=====\n"].concat();
    assert_eq!(output.stdout, expected);
    assert_eq!(output.status, Some(0), "{}", output.stderr);
    assert_contains(
        &output.stderr,
        "filename: WhoAmI/M.1.A.001/ignored consistency-token: 123-45 offset: 1 length: 2 \
         total-length: 3",
    );

    let (request, has_deadline) = received.unwrap();
    assert!(!has_deadline);
    let expected = boardd::ContentRequest {
        board_ref: Some(boardd::BoardRef {
            r#ref: Some(board_ref::Ref::Name("WhoAmI".into())),
        }),
        filename: "M.1.A.001".into(),
        consistency_token: String::new(),
        partial_options: Some(boardd::PartialOptions::default()),
    };
    assert_eq!(request, expected);

    let clients = database.collection::<Document>("client");
    let web = clients.find_one(doc! { "client_id": "web" });
    assert!(runtime.block_on(web.into_future()).unwrap().is_some());
}

#[test]
fn a_failed_start_has_the_status_1() {
    let dir = WorkDir::new("failed-start", "");
    let programs: [(&str, &[&str]); 3] = [
        (MAND, &[]),
        (BOARDD, &["-file", "a/b"]),
        (BOARDD, &["-file", "no slash"]),
    ];
    for (program, arguments) in programs {
        for (ini, error) in [("missing.ini", "missing"), ("config", "invalid ini")] {
            let output = dir.run(program, &[&["-ini", ini], arguments].concat());
            assert_eq!((output.status, &*output.stdout), (Some(1), &b""[..]));
            assert_contains(&output.stderr, "unable to initMain: e: ");
            assert_contains(&output.stderr, error);
        }
    }
}

#[test]
fn a_program_that_cannot_reach_mongodb_does_not_start() {
    let config = "[pttbbs-backend:schema]\nMONGO_PROTOCOL = invalid\n";
    let dir = WorkDir::new("no-mongodb", config);
    let output = dir.run(BOARDD, &["-ini", "test.ini", "-file", "WhoAmI/M.1.A.001"]);
    assert_eq!((output.status, &*output.stdout), (Some(1), &b""[..]));
    assert_contains(&output.stderr, "unable to new client: e: ");
    assert_contains(&output.stderr, "unable to initMain: e: ");
}

#[test]
fn a_wrong_flag_has_the_status_2() {
    let dir = WorkDir::new("wrong-flags", "");
    let unknown = "flag provided but not defined: -other";
    let cases: [(&str, &[&str], &str); 4] = [
        (MAND, &["-other"], unknown),
        (MAND, &["-path"], "flag needs an argument: -path"),
        (BOARDD, &["-other"], unknown),
        (BOARDD, &["-file"], "flag needs an argument: -file"),
    ];
    for (program, args, error) in cases {
        let output = dir.run(program, args);
        assert_eq!((output.status, &*output.stdout), (Some(2), &b""[..]));
        assert_contains(&output.stderr, error);
        assert_contains(&output.stderr, "usage: ");
    }
}

#[test]
fn a_file_without_a_board_has_the_status_2_after_the_start() {
    let runtime = Runtime::new().unwrap();
    let _database = empty_database(&runtime);
    let config = boardd_config("127.0.0.1:1");
    let dir = WorkDir::new("no-board", &config);
    for args in [&["-file", "WhoAmI"][..], &[]] {
        let output = dir.run(BOARDD, &[&["-ini", "test.ini"], args].concat());
        assert_eq!((output.status, &*output.stdout), (Some(2), &b""[..]));
        assert_contains(&output.stderr, "it has to be <board>/<filename>");
        assert_contains(&output.stderr, "usage: ");
    }
}

#[test]
fn an_answer_that_cannot_be_written_is_logged() {
    let runtime = Runtime::new().unwrap();
    let fake = Fake {
        answer: Ok(mand::ListReply::default()),
        received: Arc::default(),
    };
    let service = ManServiceServer::new(fake);
    let address = serve(&runtime, Server::builder().add_service(service));
    let config = format!("[pttbbs-backend:mand]\nGRPC_HOST = {address}\n");
    let full = fs::OpenOptions::new()
        .write(true)
        .open("/dev/full")
        .unwrap();
    let dir = WorkDir::new("full", &config);
    let output = dir.run_into(full.into(), MAND, &["-ini", "test.ini"]);
    assert_eq!(output.status, Some(0), "{}", output.stderr);
    assert_contains(&output.stderr, "unable to write to stdout: e: ");
}

#[test]
fn the_default_config_is_config_ini() {
    let config = "[pttbbs-backend:mand]\nGRPC_HOST = 127.0.0.1:1\n\
                  [pttbbs-backend:schema]\nMONGO_PROTOCOL = invalid\n";
    let dir = WorkDir::new("default-config", config);
    fs::rename(dir.0.join("test.ini"), dir.0.join("config.ini")).unwrap();

    let output = dir.run(MAND, &[]);
    assert_eq!(output.status, Some(0), "{}", output.stderr);
    assert_contains(&output.stderr, "dial tcp 127.0.0.1:1: ");

    let output = dir.run(BOARDD, &["-file", "WhoAmI/M.1.A.001"]);
    assert_eq!(output.status, Some(1));
    assert_contains(&output.stderr, "unable to new client: e: ");
}

#[test]
fn boarddreadcontent_does_not_start_without_its_tables() {
    let dir = WorkDir::new("no-tables", "");
    for section in ["[pttbbs-backend:types]", "[go-pttbbs:types]"] {
        let table = "\nBIG5_TO_UTF8 = ";
        let missing = format!("{section}{table}missing/");
        let config = TABLE_CONFIG.replace(&format!("{section}{table}"), &missing);
        fs::write(dir.0.join("test.ini"), config).unwrap();
        let output = dir.run(BOARDD, &["-ini", "test.ini", "-file", "WhoAmI/M.1.A.001"]);
        assert_eq!((output.status, &*output.stdout), (Some(1), &b""[..]));
        assert_contains(
            &output.stderr,
            "unable to initMain: e: open missing/docs/etc/",
        );
    }
}

#[test]
fn help_prints_the_usage() {
    let dir = WorkDir::new("help", "");
    for program in [BACKEND, MAND, BOARDD] {
        for flag in ["-h", "--help"] {
            let output = dir.run(program, &[flag]);
            assert_eq!((output.status, &*output.stdout), (Some(0), &b""[..]));
            let name = program.rsplit('/').next().unwrap();
            let start = format!("usage: {name} [-ini <filename>]");
            assert!(output.stderr.starts_with(&start), "{}", output.stderr);
        }
        let output = dir.run(program, &["-other", "-h"]);
        assert_eq!(output.status, Some(2), "{}", output.stderr);
        assert_contains(
            &output.stderr,
            "flag provided but not defined: -other\nusage: ",
        );
    }
}
