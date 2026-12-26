//! Compares the engine with what `tools/export-fixtures router` has recorded.

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex};

use axum::extract::Request;
use axum::http::{Method, Uri};
use serde::Deserialize;

use super::router::{init_gin_cors, new_gin_engine};
use super::testinit::{Answer, PEER, Settings, answer, list, request};
use crate::api::ApiRequest;
use crate::gin::{Engine, MatchedRoute, TrustedProxies};
use crate::testutil::fixture::json;
use crate::testutil::{block_on, serial};
use crate::types::{ALLOW_ORIGINS, TRUSTED_PROXIES};

#[derive(Deserialize)]
struct RecordedRoute {
    method: String,
    path: String,
}

#[derive(Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
struct Match {
    mode: String,
    line: String,
    prefix: String,
    refused: bool,
    status: u16,
    location: String,
    body: String,
    route: String,
    params: Vec<(String, String)>,
}

/// An engine with the same routes, whose handlers write down what they get.
fn recorder(routes: &[RecordedRoute], got: &Arc<Mutex<MatchedRoute>>) -> Arc<Engine> {
    let got = got.clone();
    let handler = async move |request: Request| {
        let route = request.extensions().get::<MatchedRoute>();
        *got.lock().unwrap() = route.unwrap().clone();
    };
    let mut engine = Engine::new(TrustedProxies::default(), Default::default());
    engine.log_to(Box::new(|_| {}));
    for route in routes {
        let method = Method::from_bytes(route.method.as_bytes()).unwrap();
        engine.handle(method, &route.path, handler.clone());
    }
    engine.no_route(handler);
    Arc::new(engine)
}

/// `ROUTER_MATCHING` names another file, for more random paths.
#[test]
fn paths_match_like_go() {
    let routes: BTreeMap<String, Vec<RecordedRoute>> = json("router/routes.json");
    let file = std::env::var("ROUTER_MATCHING");
    let file = file.unwrap_or("tests/fixtures/router/matching.jsonl".to_string());
    let lines = std::fs::read_to_string(&file).unwrap();
    let got = Arc::<Mutex<MatchedRoute>>::default();
    let engines = routes
        .iter()
        .map(|(mode, routes)| (&**mode, recorder(routes, &got)));
    let engines: BTreeMap<&str, Arc<Engine>> = engines.collect();

    let mut count = 0;
    let mut differences = Vec::new();
    for line in lines.lines() {
        let mut expected: Match = serde_json::from_str(line).unwrap();
        if expected.route.is_empty() {
            // Those of the routes that gin has tried. The handler of NoRoute does not read them.
            expected.params.clear();
        }
        let (method, target) = expected.line.split_once(' ').unwrap();
        let mut headers = vec![("Host", "backend.example")];
        if !expected.prefix.is_empty() {
            headers.push(("X-Forwarded-Prefix", &expected.prefix));
        }
        count += 1;
        if target.parse::<Uri>().is_err() {
            // The server refuses it before the engine sees it.
            assert!(expected.refused, "{expected:?}");
            continue;
        }
        *got.lock().unwrap() = MatchedRoute::default();
        let request = request(method, target, &headers);
        let answered = block_on(answer(&engines[&*expected.mode], PEER, request));

        let matched = got.lock().unwrap().clone();
        let location = answered.header("location").to_string();
        let is_redirect = !location.is_empty();
        let got = Match {
            mode: expected.mode.clone(),
            line: expected.line.clone(),
            prefix: expected.prefix.clone(),
            refused: answered.status == 400,
            status: if is_redirect { answered.status } else { 0 },
            location,
            body: if is_redirect {
                answered.body
            } else {
                String::new()
            },
            route: matched.full_path,
            params: matched.params,
        };
        if got != expected {
            differences.push(format!("got  {got:?}\nwant {expected:?}"));
        }
    }
    assert!(count >= 2000);
    let shown = differences.iter().take(20).cloned().collect::<Vec<_>>();
    assert!(
        differences.is_empty(),
        "{} of {count}:\n{}",
        differences.len(),
        shown.join("\n")
    );
}

#[derive(Deserialize)]
struct ClientIps {
    headers: Vec<Vec<(String, String)>>,
    addresses: Vec<Address>,
    refused: BTreeMap<String, String>,
    accepted: Vec<String>,
}

#[derive(Deserialize)]
struct Address {
    trusted_proxies: Vec<String>,
    remote_addr: String,
    client_ips: Vec<String>,
}

#[test]
fn the_client_ip_is_like_go() {
    let _serial = serial();
    let _settings = Settings;
    let recorded: ClientIps = json("router/client_ips.json");
    assert!(recorded.addresses.len() * recorded.headers.len() > 8000);

    for address in recorded.addresses {
        // Rust writes the zone of an address with a number only.
        let list: Vec<&str> = address.trusted_proxies.iter().map(String::as_str).collect();
        TRUSTED_PROXIES.set(super::testinit::list(&list));
        let mut router = new_gin_engine().unwrap();
        router.log_to(Box::new(|_| {}));
        router.get("/ip", async |request: ApiRequest| {
            request.context.client_ip().to_string()
        });
        let router = Arc::new(router);
        for (headers, expected) in recorded.headers.iter().zip(address.client_ips) {
            let mut all = vec![("Host", "example.com")];
            all.extend(headers.iter().map(|(name, value)| (&**name, &**value)));
            let answer = answer(&router, &address.remote_addr, request("GET", "/ip", &all));
            let got = block_on(answer).body;
            let peer = &address.remote_addr;
            assert_eq!(got, expected, "{list:?} {peer} {headers:?}");
        }
    }

    for (entry, error) in recorded.refused {
        TRUSTED_PROXIES.set(list(&["127.0.0.1", &entry]));
        let refused = new_gin_engine().err();
        assert_eq!(refused.unwrap().to_string(), error);
    }
    for entry in recorded.accepted {
        TRUSTED_PROXIES.set(list(&["127.0.0.1", &entry]));
        assert!(new_gin_engine().is_ok(), "{entry}");
    }
}

#[derive(Deserialize)]
struct RecordedCors {
    requests: Vec<CorsRequest>,
    answers: Vec<Answer>,
    lists: Vec<CorsList>,
}

#[derive(Debug, Deserialize)]
struct CorsRequest {
    method: String,
    host: String,
    target: String,
    origins: Vec<String>,
}

#[derive(Deserialize)]
struct CorsList {
    allow_origins: Vec<String>,
    panic: String,
    answers: Vec<usize>,
}

/// `docs/differences.md`: these classes match other letters and digits than those of ASCII, too.
fn matches_more_than_go(allow_origins: &[&str], origins: &[String]) -> bool {
    let has_class = |text: &&str| {
        text.starts_with('/')
            && [r"\b", r"\d", r"\w"]
                .iter()
                .any(|class| text.to_lowercase().contains(class))
    };
    allow_origins.iter().any(has_class) && !origins.concat().is_ascii()
}

fn cors_engine() -> Arc<Engine> {
    let mut router = new_gin_engine().unwrap();
    router.log_to(Box::new(|_| {}));
    init_gin_cors(&mut router);
    router.get("/x", async || "ok");
    router.post("/x", async || {
        if true {
            panic!("a test");
        }
    });
    router.options("/*path", async || "options");
    router.no_route(async || "no route");
    Arc::new(router)
}

#[test]
fn cors_is_like_go() {
    let _serial = serial();
    let _settings = Settings;
    let recorded: RecordedCors = json("router/cors.json");
    assert!(recorded.lists.len() > 25 && recorded.requests.len() > 90);

    let mut more = 0;
    for each in recorded.lists {
        let allow_origins: Vec<&str> = each.allow_origins.iter().map(String::as_str).collect();
        ALLOW_ORIGINS.set(list(&allow_origins));
        let router = catch_unwind(AssertUnwindSafe(cors_engine));
        let router = match router {
            Ok(router) => router,
            Err(panic) => {
                let text = panic.downcast_ref::<String>().unwrap();
                assert_eq!(*text, each.panic, "{allow_origins:?}");
                continue;
            }
        };
        assert_eq!(each.panic, "", "{allow_origins:?}");
        for (asked, index) in recorded.requests.iter().zip(each.answers) {
            let mut headers = vec![("Host", &*asked.host)];
            headers.extend(asked.origins.iter().map(|origin| ("Origin", &**origin)));
            let request = request(&asked.method, &asked.target, &headers);
            let got = block_on(answer(&router, PEER, request));
            let expected = &recorded.answers[index];
            if matches_more_than_go(&allow_origins, &asked.origins) && got != *expected {
                assert_eq!(expected.status, 403);
                assert_eq!(got.header("access-control-allow-origin"), asked.origins[0]);
                more += 1;
                continue;
            }
            assert_eq!(got, *expected, "{allow_origins:?} {asked:?}");
        }
    }
    assert_eq!(more, 45);
}
