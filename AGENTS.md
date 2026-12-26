# Repository Guidelines

Rust port of [pttbbs-backend](https://github.com/Ptt-official-app/pttbbs-backend) (Go), pinned at commit `9ca41f3`.
The goal is identical observable behaviour, not a redesign: same routes, responses, Mongo documents, Redis values and upstream requests.
When the Go code has a bug, port the behaviour; do not fix it. Record a difference in `docs/differences.md` only when the Rust version behaves differently, and describe only what the Rust version does. Differences that are not listed there are not allowed.
Report a security problem to the maintainers in private, also when the Go version has it too. Do not describe it in an issue, a file or a commit message.

## Layout
- One crate (lib + bins). Module names match the Go packages (`api`, `schema`, `dbcs`, ...), and files match the Go file names, so both versions can be read side by side.
- `src/pttbbs/` holds only the parts of `go-pttbbs` that the backend uses.
- `src/gocompat/` holds the Go semantics that clients, databases or upstream servers can see. `src/oidc/` holds the zitadel types, and `src/oidcop/op/` the protocol of zitadel's OpenID provider (`pkg/op`). `src/app/` is the Go package `main`: `start.rs` starts and stops the program, `graceful.rs` is appleboy/graceful, and `tools.rs` holds the programs `mandloadmanarticles` and `boarddreadcontent`, which `tests/tools.rs` runs. `tests/pttbbs_backend.rs` runs the backend itself. `src/gin/` does what gin, gin-contrib/cors and the file server of `net/http` do. `src/api/lock.rs` and `brdname_lists.rs` hold parts of the Go files `article_utils.go` and `board_utils.go`.
- Tests of `foo.rs` are in `foo_test.rs`, a `#[cfg(test)]` module next to it. `00-config.go` becomes `config_vars.rs` and `const.go` becomes `consts.rs`.
- Generated files, fixtures and lock files aside, keep a file under about 800 lines.

## Building blocks
- Types: declare every Go struct that is encoded or bound with `go_struct!`, copying the Go field names and tags, and every named type with `go_newtype!`. Add `go_string_type!` for a `type X string`, or `go_map_key!` for another map key. The macros implement `Default` (the zero value) and `GoValue`; do not derive serde for these types.
- Go `int` is `isize`, `uint` is `usize`, a pointer is `Option`, `[]T` is `Slice<T>`, `[]byte` is `Bytes`, a map is `Map`. `Slice`, `Bytes` and `Map` tell nil from empty. A string that Go may cut inside a character is a `GoString`.
- Encoding: `gocompat::json` (`to_vec`, `from_slice`, `from_stream`), `gocompat::binding` (`bind_json`, `bind_query`, `bind_form`, `bind_uri`), `gocompat::bson` (`to_document`, `to_raw_document`, `from_document`, `from_raw_document`), `gocompat::query` for go-querystring. Encoding fails where Go fails (NaN, a date after the year 9999, a `uint64` or a NUL in a key that BSON cannot hold), so pass the error on.
- Tokens: `gocompat::jwt` (`parse_hmac` is Go's `ParseJwt`, `sign_hs256`). Do not call `jsonwebtoken::decode` for them: it accepts a token one second longer than Go.
- Errors: `gocompat::error::Error` holds the text that Go returns. Declare a Go `var ErrX = errors.New(..)` as `pub const ERR_X: Error = Error::new("..")`.
- OpenID provider: `oidcop::new_provider()` reads the config and also sets `oidcop::PROVIDER`, which `auth_callback_url` needs. Pass the requests of `InitGinRouter` to `oidcop::handle`, and use the methods `create_access_token` and `verify_access_token` of the provider in the login handlers. `oidcop::Storage` implements `op::Storage`. A middleware that needs a form field reads the request with `op::form::FormRequest` and hands on `into_request()`. Tests replace the clock and the random numbers through `op::environment::Environment`.
- ZK proxy: `zk::new_zk_proxy()` and `new_zk_link_verify_proxy()` read the config, so keep one of each. `handle` takes the address of the peer and the user who is logged in.
- Router: `app::init_router()` returns the routes of `initGin()` for `gin::server::serve`, which is `http.Server` with its timeouts and its shutdown. Add a route in `src/app/router.rs` with `router.get("/board/:bid", wrapper)`, in the syntax of gin; any axum handler works. `gin::Engine` puts `ClientIP`, `ConnectInfo<SocketAddr>` and `MatchedRoute` into the extensions of each request. Headers of a handler replace those of the middlewares, unless the response has the extension `gin::AddHeaders`.
- The engine runs each request in a task of its own, so a handler runs to its end when the client goes away. A place where Go panics panics here too, and the engine answers 500, as gin does.
- Log: `app::init_log()` writes the text format of logrus, which escapes line breaks and control characters in every value. Log with `tracing`, and never print a value of a client in another way.
- MongoDB: the collections are statics in the file that declares the Go `_c` variable, and are open after `schema::init()`: `ARTICLE_C.get().find(&query, limit, Some(&fields), Some(doc! { ARTICLE_IDX_B: 1 }))`. Filters and updates are structs or `bson_m! { ARTICLE_BBOARD_ID_B => bid }`; do not build them as a `Document`, which cannot hold every value that Go can store. The projection is `get_fields::<Article, ArticleSummary>()`. Add `assert_fields` calls to `assert_all_fields` in `schema/init.rs`.
- Redis: inside `schema`, call `db::rdb_get(rdb(), &key)` and the other `db::rdb_*` functions.
- Cron: a loop takes a `ShutdownSignal`, the receiver of `watch::channel(false)`; keep the sender and send `true` to end it. The round that has begun goes on to its end, so do not drop or abort the task before the process ends. `retry_load_full_class_boards` also sleeps its hour to the end. The loops for the digests go on after a panic; it ends the others and comes out of their `JoinHandle`.
- Directories of the digests can be as deep as mand says. Go through them with a list of what is left, because a recursion of futures overflows the stack.
- `gocompat::panic::recover(future)` is Go's `recover`.
- Server: `gin::server::listen` takes the addresses of Go. `src/gin/connection.rs` keeps from hyper that a client has closed its sending side or was too slow, until the answer is written. `tests/fixtures/router/server.json` has what the server of Go does in such cases, recorded by `tools/router/server_test.go`.
- Shutdown: a background job is started with `Manager::run`. The queue closes when the HTTP server has stopped, so what a request has queued is stored. The server also waits for requests whose client is gone, through the extension `gin::server::Handling`.
- Config: declare the variables of a package with `config_vars!`, read them with `HTTP_HOST.get()`, and load them in `init_config()` with `load_config!`. Then call `init_config()` from `app::init_all_config`, in the order of the Go `main_init.go`.

```rust
#[test]
fn test_get_client() {
    let t = go_test!("TestGetClient");
    let _state = set_is_test();       // or testutil::serial() for tests that share state

    t.run("", || assert_eq!(1, 1));   // the Go name; "" is logged as #00, #01, ...
    t.run_async("found", async { }); // on the one runtime that database clients may use
}
```

- `set_is_test()` holds `serial()`, so do not take both. Never use `#[tokio::test]`: database clients stop working when the runtime they were created on ends. Use `run_async` or `testutil::block_on`.
- `testutil::mongo_dbname()` and `testutil::redis_db()` are the databases of the run. They are emptied before their first use.
- Config test of a package: `testutil::config::assert_loads_like_go("db", init_config, config_vars, reset_config_vars)`.
- Upstream answers in tests: `utils::testinit::set_is_test()` answers the HTTP requests with `mockhttp`, and `boardd::testinit::set_is_test()` and `mand::testinit::set_is_test()` the gRPC calls. For another answer, use `utils::replace_backend(Arc::new(|url: &str, params: &dyn Any, result: &mut dyn Any| ..))` or `mand::replace_cli(Arc::new(MyClient))`. Each returns a guard that restores the previous state; bind it after `set_is_test()` of `types`, because none of them holds `serial()`.
- `testutil::http_server::HttpServer` is a real server for tests of the requests themselves.
- `schema::testinit::set_is_test()` opens the collections and empties the databases when it is dropped. Take the guards of `types` and `db` before it. In `schema` itself, `testinit::setup_test()` takes all of them.
- What Go stores: add a value of each new kind of document to `tools/schema/values_test.go` and `src/schema/go_values_test.rs`, and each new name to `src/schema/go_compat_test.rs`. Then run `tools/export-fixtures schema`. `src/schema/go_version_test.rs` lets both versions read what the other one stored, in every run of `scripts/check.sh`.
- What the functions of `schema` do: `tools/export-fixtures schema` also writes the commands that MongoDB gets from them (`tools/schema/commands_test.go`, and `article_search_test.go` for searches in several rounds), the results of those without a database (`tools/schema/article_cases_test.go`), the calls on boards and users with both (`user_calls_test.go`, and `user_random_calls_test.go` with random arguments) and the variables of the Go tests that are too large to copy, which `testutil::fixture::schema_var("testComments0")` reads. A second export must only change `state.json`. To add a call to those on boards and users, record it in Go with `r.call(Function, arguments...)`; Rust needs an entry in `go_user_calls_test.rs` only for a function that it does not have yet. The Rust side records with `db::command_log::Recording`, because the profiler of MongoDB leaves out operations on a busy server.
- Test data of `dbcs`: `tools/export-fixtures dbcs` writes `tests/fixtures/dbcs/`. `testutil::fixture::dbcs_var("test0", "testContent0Big5")` reads a Go variable, and `dbcs_table("TestCalcEDBlocks")` the table of a Go test. A second export must not change any file.
- What the functions of `dbcs` return: `src/dbcs/go_cases_test.rs` compares them with the results of Go for the arguments in `cases.bson`. After a change, compare more random arguments: `tools/export-fixtures dbcs-cases 10000 2` writes 10000 for each function with the seed 2 (1000 for `IntegrateComments`, which uses the database), and `DBCS_CASES=$PWD/target/export-fixtures/dbcs-cases.bson scripts/test-env cargo test --release --lib dbcs::go_cases -- --nocapture` reads them. Add a new function to `rustFunctions` in `tools/dbcs/cases_test.go` and to `call`, and arguments at a boundary to `tools/dbcs/edges_test.go`.
- What `apitypes` and `mock` return: `src/apitypes/go_cases_test.rs` compares every conversion and its JSON with `tests/fixtures/apitypes/cases.bson`. For more random arguments, `tools/export-fixtures apitypes 3000 2 target/apitypes.bson` writes 3000 for each function with the seed 2, and `APITYPES_CASES=target/apitypes.bson` makes the test read them. Add a new function to `tools/apitypes/functions.go` and to `call`.
- What the comment queue does to MongoDB: `src/queue/go_cases_test.rs` runs the steps of `tests/fixtures/queue/cases.bson` and compares the errors, the order of the operations and the documents. `tools/export-fixtures queue 200 2 target/queue.bson` writes 200 random articles, and `QUEUE_CASES` names the file to read.
- What a round of a cron job sends, logs and stores: `tools/export-fixtures cron` runs the rounds of `tools/cron/*_rounds_test.go` with Go, and `src/cron/go_cases_test.rs` repeats them. It also exports what a loop logs around a round. A second export must not change the files. `src/cron/loops_test.rs` shows how to test a loop with a clock that only the test moves.
- A test that queues tasks takes `queue::testinit::set_is_test()` after the guards of `types`, `db` and `schema`. Call `queue::close().await` instead of sleeping when the tasks have to be done.
- Test data of the OpenID provider: `tools/export-fixtures oidc` records `tests/fixtures/oidc/` with a fixed clock and seeded random numbers, so a recording is the same every time and is compared byte by byte. `tools/export-fixtures oidc-verify` checks the other way round: the Go version uses the code and the tokens that the Rust version has just issued.
- `testutil::go_server::GoServer` runs the OpenID provider and the ZK proxy of the Go version on the databases of the test (`tools/oidcop/`). `src/oidcop/go_compare_test.rs` runs the same steps with Go, with Rust and with both in turns, and compares the answers and the commands that Redis and MongoDB get. Add a flow to `go_flows_test.rs`, and a call to the storage to `go_storage_test.rs`; a new function needs an entry in `go_calls_test.rs` and `tools/oidcop/calls_test.go`. `tools/export-fixtures oidcop` writes the signing key files and what Go makes of them.
- `testutil::raw_http` sends and receives HTTP/1.1 as bytes. `src/zk/go_proxy_test.rs` uses it to compare the proxies.
- Tests run in the root of the crate, so `../docs/x` and `testcase/x` of a Go package become `docs/x` and `testcase/x`.

## Tests
- Every Go test case has a Rust counterpart with the same inputs and expected values. Each case runs through the case helper, which logs `<package>/<TestName>/<subtest>`; `scripts/test-parity` compares the log with `tests/go-tests/<package>.txt`.
- `tests/pending.txt` is for Go tests that are not ported yet. It is empty, and nothing may be added.
- `tests/exceptions/<package>.txt` lists cases that cannot exist in Rust, one per line as `<case> <reason>`. Adding one needs the approval of a maintainer.
- Expected values come from the Go code: export them with the Go tools in `tools/`, or copy them from the Go test. Never take them from the Rust output.
- Tests need MongoDB on `127.0.0.1:27017` (replica set) and Redis on `127.0.0.1:6379`, which `scripts/test-databases start` runs in Docker. Run them through `scripts/check.sh` or `scripts/test-env cargo test --lib schema::`, which give each run its own Mongo database, Redis DB number and build directory. More than 15 runs at once wait for each other.
- `scripts/check.sh` also needs Go and the source of the Go version, and fails without them; `tools/export-fixtures` says where it looks. The tests that start the Go version are behind the feature `go-compat`, so `scripts/test-env cargo test` works without Go.
- Do not share a build directory between worktrees in another way: cargo cannot tell them apart and may run the tests of the other one.
- Tests that touch the database, global config or the queue are serialized. Pure functions run in parallel.

## API handlers

A Go file of `api` with a handler has a module of the same name, already declared in `src/api/mod.rs`. The handler takes and returns what it does in Go, so its Go test can be copied case by case; the wrapper binds the request, finds the user and writes the answer.

```rust
pub const GET_BOARD_TITLE_R: &str = "/board/:bid/title";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct GetBoardTitleParams {
        pub fields: String => Fields json:"fields,omitempty" form:"fields,omitempty" url:"fields,omitempty";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct GetBoardTitlePath {
        pub fboard_id: FBoardID => FBoardID uri:"bid";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct GetBoardTitleResult {
        pub title: String => Title json:"title";
        pub token_user: UUserID => TokenUser json:"tokenuser,omitempty";
    }
}

pub async fn get_board_title_wrapper(request: ApiRequest) -> Response {
    let (params, path) = Default::default();
    login_required_path_query(get_board_title, params, path, request).await
}

pub async fn get_board_title(
    _remote_addr: &str,
    user: &UserInfo,
    _params: &GetBoardTitleParams,
    path: &GetBoardTitlePath,
    _c: &Context,
) -> ApiResult<GetBoardTitleResult> {
    let board_id = to_board_id(&path.fboard_id).await;
    let board_id = board_id.map_err(|e| Failure::new(board_id_err_to_status_code(&e), e))?;
    check_user_board_perm_readable(user, &board_id).await.or_fail(403)?;
    let summary = get_board_summary(&board_id).await.or_fail(500)?;
    let summary = summary.ok_or(Failure::new(404, ERR_NO_BOARD))?;
    Ok(GetBoardTitleResult {
        title: summary.title,
        token_user: user.user_id.clone(),
    })
}
```

- Params with other defaults in Go (`NewXxxParams`) are passed to the wrapper with those values.
- `return nil, 500, err` is `.or_fail(500)?`, or `Failure::new(500, ERR_X)`. A failed `backend_get` or `backend_post` brings its own status: `.or_fail_with_status()?`. Keep the status code of the Go line even when a 5xx is hidden from the client, and use `with_status` where a caller replaces it.
- Each wrapper of Go has a function of the same name in snake case, such as `login_required_json` for `LoginRequiredJSON`. A handler for a redirect returns `RedirectResult`.
- `set_cookie`, `remove_cookie` and the headers of `Context` are added to the answer that the wrapper writes, whether the handler fails or not.
- The user of a handler comes from the wrapper. Do not read a user id, `is_over18` or the client address from the request in another way.
- axum only takes a handler whose future is `Send`. Add a new shared `async fn` to `src/api/send_test.rs`, so that one that is not `Send` fails there.
- Work under the lock of an article goes through `ArticleLock::take(key).await?.hold_during(..)`, which gives the lock back after a panic too.

The test of the handler, and of its wrapper:

```rust
#[test]
fn test_get_board_title() {
    let t = go_test!("TestGetBoardTitle");
    let _state = setup_test();      // everything of Go's `setupTest`; take no other guard
    let _provider = use_provider(); // only for `log_in`
    block_on(async {
        let sysop = api_var("testUserSYSOP_b"); // a variable of the Go tests
        deserialize_user_detail_and_update_db_for_test(&sysop, NanoTS(123456890000000000)).await;
        let boards = [api_var("testBoardSummaryWhoAmI_b")];
        let update_nano_ts = NanoTS(123456890000000000);
        let user_id = "SYSOP".into();
        let stored = deserialize_user_boards_and_update_db(&user_id, &boards, update_nano_ts);
        stored.await.unwrap();
    });

    t.run_async("", async {
        let user = UserInfo::new("SYSOP".into(), true);
        let params = GetBoardTitleParams::default();
        let path = GetBoardTitlePath {
            fboard_id: "WhoAmI".into(),
        };
        let c = Context::default(); // or TestRequest::get(..).context()
        let got = get_board_title(TEST_IP, &user, &params, &path, &c).await;
        assert_eq!(got.unwrap().token_user.0, "SYSOP");

        let access_token = log_in("SYSOP").await;
        let request = TestRequest::get("/board/WhoAmI/title", &params).user(&access_token);
        let response = request.send(GET_BOARD_TITLE_R, get(get_board_title_wrapper)).await;
        assert_eq!(response.status, 200);
        assert_eq!(response.json::<GetBoardTitleResult>().token_user.0, "SYSOP");
    });
}
```

- In these tests every remote address is valid and `set_cookie` does nothing, as in the Go tests. `go_wrappers_test.rs` shows how to test without that.
- `enable_all_guest_mode()` is Go's `enableAllGuestMode`. Take it after `setup_test()`.
- `tools/export-fixtures api` writes `tests/fixtures/api/`: the variables of the Go tests (`testcases.bson`), and what Go answers for requests to every kind of wrapper (`wrappers.json`), for users on boards (`perms.bson`), for the files of the board lists (`lists.json`), for the lines of an article that goes to go-pttbbs (`lines.json`), for the handlers that read articles (`articles.bson`, with what was stored before the requests), for the handlers of boards and favorites with their requests to go-pttbbs (`boards.json`), for the account handlers (`accounts.json`), for the handlers that write articles, comments and ranks (`writes.json`, on the database in `writes_db.json`, and `writes_bindings.json` for their params) and for the small functions. A second export only changes `csrf_tokens.json` and `perms.bson`, which contain times. Add a request to `tools/api/wrappers_test.go` when a handler needs something of a wrapper that no recorded request shows. Add a step to `tools/api/boards_test.go` for another request to a handler of boards or favorites. `tools/export-fixtures api '^TestRustArticles$'` runs only one of the recorders.
- `src/api/go_accounts_test.rs` repeats the scenarios of `tools/api/accounts_scenarios_test.go` and compares the response, the requests to go-pttbbs, the mails, the log of the login, and what changes in MongoDB and Redis. Values that differ in each run have names there, such as `{jwt 1}`. It also fails when a password, a token or an e-mail address is in the log of the Rust version but not in that of Go. After a change of the scenarios, run `tools/export-fixtures api '^TestRustAccounts$'`.
- `tools/export-fixtures router` writes `tests/fixtures/router/`: the routes of both modes, and what the router of Go answers and logs for requests over TCP (`requests.json`) and for incomplete ones (`connections.json`), for `ClientIP` and CORS. A second export must only change `server.json`: its `sessions` are recorded in parallel, so the `answers` they refer to by number come in another order. After a new route, or for another request, edit `tools/router/requests_test.go`; `src/app/go_router_test.rs` sends the requests again. For more random paths, `RUST_TEST='^TestRustMatching$' tools/export-fixtures router 100000 2 target/router` writes 100000 for each mode with the seed 2, and `ROUTER_MATCHING=target/router/matching.jsonl` makes the test read them.
- `src/app/testinit.rs` has what tests of the router share: `set_up_service()` (instead of `api::testinit::setup_test()`), `Server::start(engine)` for a real connection and `answer(..)` without one.
- `src/api/go_writes_test.rs` repeats the scenarios of `tools/api/writes_cases_test.go` and `writes_comments_test.go`. It compares the response, each request to go-pttbbs with the locks that are held during it, the locks that are left, and the documents of MongoDB that a step has changed. Times from the clock have names there, such as `{time 1}`. A step can let MongoDB refuse to change a collection, let go-pttbbs answer too late, or give the lock to somebody else. After a change of the scenarios, run `tools/export-fixtures api '^TestRustWrite'`.

## Behaviour that is easy to get wrong
- JSON output follows Go `encoding/json`: `<`, `>`, `&`, U+2028 and U+2029 escaped, nil slices as `null`, `omitempty`, struct field order, sorted map keys.
- JSON input: keys match case-insensitively, trailing data after the object is accepted, and error messages contain the Go struct and field names because they reach the client. `binding:"required"` treats a zero value as missing.
- `FormJSON` falls back to form binding after the JSON decoder has consumed the body, so body values are normally lost; query values still work.
- BSON: `int`, `uint8`, `int8` are int32 (int64 only when out of range); `uint32`, `int64` are int64; `[]byte` is binary; nil is null.
- Redis times are RFC3339Nano; the zero time is year 1; `max_auth_age` is integer nanoseconds.
- The OIDC code and opaque tokens are AES-256-GCM JWEs; the older CFB form is still accepted.
- The CSRF JWT accepts any HMAC algorithm and has no expiry leeway.
- A wrong method and an unregistered HEAD reach NoRoute. A trailing slash redirects: GET 301, POST 307, without the security headers.
- A disallowed Origin gets 403 with an empty body. Allowing all origins answers `*` with credentials. `/api/oidc/*` has the OP's own CORS on top of that of the whole site, as in Go.
- Cookies: query-escaped value, attribute order Path, Max-Age, HttpOnly, Secure, SameSite. Reading does not unescape.
- Config search order: `/etc/go-pttbbs`, `/etc/pttbbs-backend`, current directory. `# comments` after a value are dropped. The flag is `-ini`, with one dash.
- Go sets the Host header to a value containing `http://`, which its client drops. Do not send it.

## Code style
- `cargo fmt`, and `cargo clippy --all-targets --features go-compat -- -D warnings` is clean.
- Comments are in English and only explain why.
- No `unwrap` or `expect` outside tests unless the invariant is explained.

<!-- plyline:start -->
## Plyline

If `git config plyline.check` prints anything in your clone, run `plyline rules` before you start a task and follow the rules it prints. If the `plyline` command is missing, tell the person who gave you the task. If `git config plyline.check` prints nothing, Plyline isn't set up in your clone: ignore this section.
<!-- plyline:end -->
