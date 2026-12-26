use axum::routing::{MethodRouter, get};

use super::testinit::{TestRequest, setup_test};
use super::*;
use crate::go_test;
use crate::testutil::block_on;
use crate::types::{BRDNAME_BLACK_LIST_MAP_FILENAME, BRDNAME_WHITE_LIST_MAP_FILENAME};

/// Files with a list each. Dropping it brings back the real names.
struct ListFiles {
    names: [String; 2],
    previous: [String; 2],
}

impl ListFiles {
    fn write(name: &str, white_list: &str, black_list: &str) -> Self {
        let filename = |list: &str| {
            let name = format!("refresh-{name}-{list}-{}.yaml", std::process::id());
            let filename = std::env::temp_dir().join(name);
            filename.to_str().unwrap().to_string()
        };
        let names = [filename("white"), filename("black")];
        std::fs::write(&names[0], white_list).unwrap();
        std::fs::write(&names[1], black_list).unwrap();
        ListFiles {
            previous: [
                BRDNAME_WHITE_LIST_MAP_FILENAME.replace(names[0].clone()),
                BRDNAME_BLACK_LIST_MAP_FILENAME.replace(names[1].clone()),
            ],
            names,
        }
    }

    fn remove(&self) {
        for name in &self.names {
            let _ = std::fs::remove_file(name);
        }
    }
}

impl Drop for ListFiles {
    fn drop(&mut self) {
        self.remove();
        let [white, black] = std::mem::take(&mut self.previous);
        BRDNAME_WHITE_LIST_MAP_FILENAME.set(white);
        BRDNAME_BLACK_LIST_MAP_FILENAME.set(black);
    }
}

fn n_boards() -> (usize, usize) {
    let white_list = BRDNAME_WHITE_LIST_MAP.get().map_or(0, |list| list.len());
    let black_list = BRDNAME_BLACK_LIST_MAP.get().map_or(0, |list| list.len());
    (white_list, black_list)
}

#[test]
fn test_refresh_brdname_list_map_all_guest_only_from_local() {
    let _t = go_test!("TestRefreshBrdnameListMapAllGuestOnlyFromLocal");
    let _state = setup_test();
    let _files = ListFiles::write("handler", "WhoAmI: 1\n", "Test: true\n");
    let (user, params, c) = (UserInfo::default(), NoParams {}, Context::default());

    let refused = Failure::new(403, ERR_INVALID_REMOTE_ADDR);
    block_on(async {
        let addr = "203.0.113.7";
        let white = refresh_brdname_white_list_map_all_guest(addr, &user, &params, &c).await;
        assert_eq!(white.unwrap_err(), refused);
        let black = refresh_brdname_black_list_map_all_guest(addr, &user, &params, &c).await;
        assert_eq!(black.unwrap_err(), refused);
    });
    assert_eq!(n_boards(), (0, 0));

    block_on(async {
        let addr = "127.0.0.1";
        let white = refresh_brdname_white_list_map_all_guest(addr, &user, &params, &c).await;
        assert_eq!(white.unwrap().total, 1);
        let black = refresh_brdname_black_list_map_all_guest(addr, &user, &params, &c).await;
        assert_eq!(black.unwrap().total, 1);
    });
    let white_list = BRDNAME_WHITE_LIST_MAP.get().unwrap();
    assert_eq!(white_list.get(&"WhoAmI".to_string()), Some(&1));
    let black_list = BRDNAME_BLACK_LIST_MAP.get().unwrap();
    assert_eq!(black_list.get(&"Test".to_string()), Some(&true));
}

fn refresh_routes() -> [(&'static str, MethodRouter, &'static str); 2] {
    [
        (
            REFRESH_BRDNAME_WHITE_LIST_MAP_R,
            get(refresh_brdname_white_list_map_all_guest_wrapper),
            r#"{"total":2}"#,
        ),
        (
            REFRESH_BRDNAME_BLACK_LIST_MAP_R,
            get(refresh_brdname_black_list_map_all_guest_wrapper),
            r#"{"total":3}"#,
        ),
    ]
}

async fn refresh_from(client_ip: &str, route: &str, handler: MethodRouter) -> (u16, String) {
    // The headers must not make a request a local one.
    let request = TestRequest::get(route, &NoParams {})
        .client_ip(client_ip)
        .header("X-Forwarded-For", "127.0.0.1")
        .header("Host", "localhost");
    let response = request.send(route, handler).await;
    (response.status.as_u16(), response.body)
}

#[test]
fn the_routes_only_refresh_the_lists_for_the_server_itself() {
    let _state = setup_test();
    let files = ListFiles::write("wrapper", "A: 1\nB: 2\n", "C: true\nD: true\nE: false\n");
    block_on(async {
        for client_ip in [
            "203.0.113.7",
            "127.0.0.2",
            "10.0.0.1",
            "::ffff:127.0.0.1",
            "",
        ] {
            for (route, handler, _) in refresh_routes() {
                let got = refresh_from(client_ip, route, handler).await;
                let refused = r#"{"Msg":"invalid remote addr","tokenuser":""}"#.to_string();
                assert_eq!(got, (403, refused), "{client_ip} {route}");
            }
        }
        assert_eq!(n_boards(), (0, 0));

        for client_ip in ["127.0.0.1", "::1"] {
            for (route, handler, want) in refresh_routes() {
                let got = refresh_from(client_ip, route, handler).await;
                assert_eq!(got, (200, want.to_string()), "{client_ip} {route}");
            }
        }
        assert_eq!(n_boards(), (2, 3));

        files.remove();
        for (route, handler, _) in refresh_routes() {
            let got = refresh_from("127.0.0.1", route, handler).await;
            let failed = r#"{"Msg":"Internal Server Error","tokenuser":""}"#.to_string();
            assert_eq!(got, (500, failed), "{route}");
        }
    });
    assert_eq!(n_boards(), (2, 3), "a failure keeps the lists");
}
