//! The routes of both modes and the middlewares: `initGin` in `main.go`.

use std::path::PathBuf;
use std::sync::Arc;

use axum::extract::Request;
use axum::handler::Handler;
use axum::http::HeaderMap;
use axum::http::header::{
    CONTENT_SECURITY_POLICY, HeaderValue, X_CONTENT_TYPE_OPTIONS, X_FRAME_OPTIONS,
};
use axum::middleware::from_fn;

use crate::api::*;
use crate::gin::{AddHeaders, Cors, Engine, Router, TrustedProxies};
use crate::gocompat::error::Result;
use crate::oidcop;
use crate::oidcop::op::response::clean_path;
use crate::types::{ALLOW_ORIGINS, API_PREFIX, IS_ALL_GUEST, STATIC_DIR, TRUSTED_PROXIES};
use crate::zk::{ZkProxy, new_zk_link_verify_proxy, new_zk_proxy};

const STATIC_FILES: [&str; 6] = [
    "asset-manifest.json",
    "favicon.ico",
    "logo192.png",
    "logo512.png",
    "manifest.json",
    "robots.txt",
];

fn with_prefix(path: &str) -> String {
    API_PREFIX.get() + path
}

fn with_v1_prefix(path: &str) -> String {
    API_PREFIX.get() + "/v1" + path
}

fn with_v1_zk_prefix(path: &str) -> String {
    API_PREFIX.get() + "/v1/zk" + path
}

/// The router for `gin::server::serve`. It reads the config, and sets the provider of the tokens unless
/// everybody is a guest.
///
/// Panics if `ALLOW_ORIGINS` has an entry that is not usable.
pub fn init_router() -> Result<Router> {
    init_gin().map(Router::from)
}

pub(super) fn init_gin() -> Result<Engine> {
    if IS_ALL_GUEST.get() {
        init_gin_all_guest()
    } else {
        init_gin_core()
    }
}

/// An engine that takes the address of the client only from the proxies in the config.
pub(super) fn new_gin_engine() -> Result<Engine> {
    let proxies = TRUSTED_PROXIES.get();
    let proxies = proxies.iter().map(|each| each.trim());
    let proxies = TrustedProxies::new(proxies.filter(|each| !each.is_empty()))?;
    Ok(Engine::new(proxies, security_headers()))
}

/// Keeps other sites from framing the pages (clickjacking on login / register / password pages) and
/// browsers from sniffing content types.
fn security_headers() -> HeaderMap {
    HeaderMap::from_iter([
        (X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff")),
        (X_FRAME_OPTIONS, HeaderValue::from_static("SAMEORIGIN")),
        (
            CONTENT_SECURITY_POLICY,
            HeaderValue::from_static("frame-ancestors 'self'"),
        ),
    ])
}

fn init_gin_all_guest() -> Result<Engine> {
    let mut router = new_gin_engine()?;
    init_gin_cors(&mut router);

    router.options("/*path", options_wrapper);

    router.get(&with_prefix(INDEX_R), index_wrapper);
    router.get(&with_prefix(GET_VERSION_R), get_version_wrapper);
    guest_routes(&mut router, with_prefix);
    router.get(&with_prefix(GET_USER_ID_R), get_user_id_all_guest_wrapper);

    init_gin_static(&mut router);
    Ok(router)
}

fn init_gin_core() -> Result<Engine> {
    let zk_handler = |zk_proxy: ZkProxy| {
        let zk_proxy = Arc::new(zk_proxy);
        move |request: ApiRequest| {
            let zk_proxy = zk_proxy.clone();
            async move {
                let mut response = zk_proxy_wrapper(&zk_proxy, request).await;
                response.extensions_mut().insert(AddHeaders);
                response
            }
        }
    };
    let zk = zk_handler(new_zk_proxy());
    let zk_link_verify = zk_handler(new_zk_link_verify_proxy());

    let mut router = new_gin_engine()?;
    init_gin_cors(&mut router);
    init_oidc_routes(&mut router)?;

    router.options("/*path", options_wrapper);

    for with_prefix in [with_prefix, with_v1_prefix] {
        router.get(&with_prefix(INDEX_R), index_wrapper);
        router.get(&with_prefix(GET_VERSION_R), get_version_wrapper);

        // register/login
        router.post(&with_prefix(REGISTER_CLIENT_R), register_client_wrapper);
        router.post(
            &with_prefix(ATTEMPT_REGISTER_USER_R),
            limited(attempt_register_user_wrapper),
        );
        router.get(
            &with_prefix(REGISTER_USER_R),
            limited(register_user_wrapper),
        );
        router.post(
            &with_prefix(ATTEMPT_LOGIN_R),
            limited(attempt_login_wrapper),
        );
        router.post(&with_prefix(LOGIN_R), limited(login_wrapper));
        router.post(&with_prefix(LOGOUT_R), logout_wrapper);
        router.post(&with_prefix(REFRESH_R), refresh_wrapper);

        guest_routes(&mut router, with_prefix);

        // board
        router.get(
            &with_prefix(LOAD_GENERAL_BOARDS_R),
            load_general_boards_wrapper,
        );
        router.get(
            &with_prefix(LOAD_AUTO_COMPLETE_BOARDS_R),
            load_auto_complete_boards_wrapper,
        );
        router.get(&with_prefix(LOAD_CLASS_BOARDS_R), load_class_boards_wrapper);
        router.post(&with_prefix(CREATE_BOARD_R), create_board_wrapper);

        // user
        router.get(&with_prefix(GET_MY_USER_INFO_R), get_my_user_info_wrapper);
        router.get(&with_prefix(GET_USER_INFO_R), get_user_info_wrapper);
        router.get(&with_prefix(GET_USERNAME_R), get_username_wrapper);
    }

    let without_prefix = str::to_string as fn(&str) -> String;
    for with_prefix in [without_prefix, with_v1_zk_prefix] {
        router.post(&with_prefix(ZK_CREATE_CHALLENGE_R), zk.clone());
        router.get(&with_prefix(ZK_GET_CHALLENGE_R), zk.clone());
        router.get(&with_prefix(ZK_SMT_ROOT_STATUS_R), zk.clone());
        router.get(&with_prefix(ZK_ISSUER_CERT_STATUS_R), zk.clone());
        router.post(&with_prefix(ZK_LINK_VERIFY_R), zk_link_verify.clone());
    }

    init_gin_static(&mut router);
    Ok(router)
}

/// The routes of boards and articles that both modes have. They answer users as guests.
fn guest_routes(router: &mut Engine, with_prefix: fn(&str) -> String) {
    // board
    router.get(
        &with_prefix(LOAD_POPULAR_BOARDS_R),
        load_popular_boards_all_guest_wrapper,
    );
    router.get(
        &with_prefix(GET_BOARD_DETAIL_R),
        get_board_detail_all_guest_wrapper,
    );
    router.get(
        &with_prefix(GET_BOARD_SUMMARY_R),
        get_board_summary_all_guest_wrapper,
    );
    router.get(
        &with_prefix(REFRESH_BRDNAME_WHITE_LIST_MAP_R),
        refresh_brdname_white_list_map_all_guest_wrapper,
    );
    router.get(
        &with_prefix(REFRESH_BRDNAME_BLACK_LIST_MAP_R),
        refresh_brdname_black_list_map_all_guest_wrapper,
    );

    // article
    router.get(
        &with_prefix(LOAD_GENERAL_ARTICLES_R),
        load_general_articles_all_guest_wrapper,
    );
    router.get(
        &with_prefix(LOAD_BOTTOM_ARTICLES_R),
        load_bottom_articles_all_guest_wrapper,
    );
    router.get(
        &with_prefix(GET_ARTICLE_R),
        get_article_detail_all_guest_wrapper,
    );
    router.get(
        &with_prefix(GET_ARTICLE_BLOCKS_R),
        get_article_blocks_all_guest_wrapper,
    );

    // comments
    router.get(
        &with_prefix(LOAD_ARTICLE_COMMENTS_R),
        load_article_comments_all_guest_wrapper,
    );
}

fn limited<T: 'static>(handler: impl Handler<T, ()>) -> impl Handler<T, ()> {
    handler.layer(from_fn(auth_rate_limit_by_ip))
}

/// `oidcop.InitGinRouter`.
fn init_oidc_routes(router: &mut Engine) -> Result<()> {
    let provider = oidcop::new_provider()?;
    let oidc_handler = move |request: Request| oidcop::handle(provider.clone(), request);
    router.get("/.well-known/openid-configuration", oidc_handler.clone());
    router.get("/api/oidc/*path", oidc_handler.clone());
    router.post("/api/oidc/*path", oidc_handler);
    Ok(())
}

pub(super) fn init_gin_cors(router: &mut Engine) {
    router.use_cors(Cors::new(&ALLOW_ORIGINS.get()));
}

fn init_gin_static(router: &mut Engine) {
    // html
    router.get(ROOT_HTML_R, index_html_wrapper);
    router.get(INDEX_HTML_R, index_html_wrapper);

    router.get(REGISTER_HTML_R, register_html_wrapper);
    router.get(LOGIN_HTML_R, login_html_wrapper);

    router.get(USER_HTML_R, user_html_wrapper);
    router.get(USER_CHANGE_PASSWD_HTML_R, user_change_passwd_html_wrapper);
    router.get(
        USER_ATTEMPT_CHANGE_EMAIL_HTML_R,
        user_attempt_change_email_html_wrapper,
    );
    router.get(USER_CHANGE_EMAIL_HTML_R, user_change_email_html_wrapper);
    router.get(
        USER_ATTEMPT_SET_ID_EMAIL_HTML_R,
        user_attempt_set_id_email_html_wrapper,
    );
    router.get(USER_SET_ID_EMAIL_HTML_R, user_set_id_email_html_wrapper);

    // static
    router.directory("/static", in_static_dir("static"));
    router.directory("/assets", in_static_dir("assets"));

    // static files
    for each in STATIC_FILES {
        router.file(&format!("/{each}"), in_static_dir(each));
    }

    router.no_route(all_html_wrapper);
}

/// `filepath.Join` with `STATIC_DIR`.
fn in_static_dir(name: &str) -> PathBuf {
    let directory = STATIC_DIR.get();
    let path = if directory.is_empty() {
        name.to_string()
    } else {
        let path = clean_path(format!("{directory}/{name}").as_bytes());
        String::from_utf8_lossy(&path).into_owned()
    };
    path.into()
}
