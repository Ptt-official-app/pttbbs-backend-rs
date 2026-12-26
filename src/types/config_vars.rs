use super::service_mode::{PRODUCTION, ServiceMode};
use super::types::NanoTS;
use crate::config_vars;
use crate::gocompat::{Bytes, Duration, Slice};
use crate::pttbbs::bbs::UUserID;

fn list(items: &[&str]) -> Slice<String> {
    items.iter().map(|item| item.to_string()).collect()
}

config_vars! {
    /// can be DEV, PRODUCTION, STAGING, INFO, DEBUG
    SERVICE_MODE: ServiceMode = PRODUCTION.into();

    HTTP_SCHEME: String = "http://".into();
    HTTP_HOST: String = "localhost:3457".into();
    /// Serves the prometheus `/metrics`, internal only. Empty: disabled.
    METRICS_HOST: String = "".into();
    /// For constructing article urls.
    URL_PREFIX: String = "http://localhost:3457/bbs".into();
    GO_PTTBBS_PREFIX: String = "http://localhost:3456/v1".into();
    FRONTEND_PREFIX: String = "http://localhost:5173".into();
    FRONTEND_LOGIN_URL: String = "http://localhost:5173/login".into();
    FRONTEND_INIT_URL: String = "http://localhost:5173/init".into();
    FRONTEND_ERR_URL: String = "http://localhost:5173/error".into();
    API_PREFIX: String = "/api".into();
    REGISTER_USER_URL: String = "http://localhost:3457/api/account/register".into();
    ZK_PREFIX: String = "http://localhost:3458".into();
    ZK_RESPONSE_HEADER_TIMEOUT_TS: isize = 30;
    EMAIL_URL: String = "http://localhost:3457".into();

    OIDC_OP_KEY: String = "oidc-op-key".into();
    OIDC_OP_KEY_ID: String = "oidc-op-key-id".into();
    OIDC_OP_POST_LOGOUT_URL: String = "http://localhost:5173".into();
    OIDC_OP_ISSUER: String = "http://localhost:3457".into();
    OIDC_OP_IS_ALLOW_HTTP: bool = true;
    /// PEM (PKCS#8) ed25519 private key for signing access tokens. Empty: a random key is
    /// generated on every start.
    OIDC_OP_SIGNING_KEY_FILE: String = "".into();

    PTTSYSOP: UUserID = "SYSOP".into();
    BBSNAME: String = "新批踢踢".into();
    BBSNAME_EN: String = "NeoPTT".into();
    SENDER_SUFFIX: String = "管理員".into();

    STATIC_DIR: String = "docs/examples".into();
    ALLOW_ORIGINS: Slice<String> = list(&["*"]);
    BLOCKED_REFERERS: Slice<String> = list(&[]);
    /// Only these peers may set X-Forwarded-For.
    TRUSTED_PROXIES: Slice<String> = list(&["127.0.0.1", "::1"]);
    IS_ALLOW_CROSSDOMAIN: bool = true;

    TOKEN_COOKIE_SUFFIX: String = "".into();

    CSRF_SECRET: Bytes = "test_csrf_secret".into();
    CSRF_TOKEN: String = "csrftoken".into();
    CSRF_TOKEN_TS: isize = 3600;
    CSRF_TOKEN_TS_DURATION: Duration = Duration::from_secs(3600);

    ACCESS_TOKEN_NAME: String = "token".into();
    ACCESS_TOKEN_EXPIRE_TS: isize = 86400;
    ACCESS_TOKEN_EXPIRE_TS_DURATION: Duration = Duration::from_secs(86400);
    ACCESS_TOKEN_SECRET: Bytes = "access_token_secret".into();

    REFRESH_TOKEN_NAME: String = "refresh_token".into();
    REFRESH_TOKEN_EXPIRE_TS: isize = 86400;
    REFRESH_TOKEN_EXPIRE_TS_DURATION: Duration = Duration::from_secs(86400);
    REFRESH_TOKEN_SECRET: Bytes = "refresh_token_secret".into();

    IS_OVER_18_NAME: String = "over18".into();
    IS_OVER_18_VALUE: String = "1".into();

    EMAIL_TOKEN_NAME: String = "token".into();
    EMAIL_FROM: String = "noreply@localhost".into();
    EMAIL_SERVER: String = "localhost:25".into();

    EMAILTOKEN_TITLE_TEMPLATE: String =
        "增加 __BBSNAME__ 的聯絡信箱 (Adding __BBSNAME_EN__ Contact Email)".into();
    EMAILTOKEN_TITLE: String = "增加 新批踢踢 的聯絡信箱 (Adding NeoPTT Contact Email)".into();
    EMAILTOKEN_TEMPLATE: String = "docs/etc/emailtoken.template".into();
    EMAILTOKEN_TEMPLATE_CONTENT: String = "__EMAIL__, __USER__, __URL__".into();

    IDEMAILTOKEN_TITLE_TEMPLATE: String =
        "更換 __BBSNAME__ 的認證信箱 (Updating __BBSNAME_EN__ Identity Email)".into();
    IDEMAILTOKEN_TITLE: String = "更換 新批踢踢 的認證信箱 (Updating NeoPTT Identity Email)".into();
    IDEMAILTOKEN_TEMPLATE: String = "docs/etc/idemailtoken.template".into();
    IDEMAILTOKEN_TEMPLATE_CONTENT: String = "__EMAIL__, __USER__, __URL__".into();

    ATTEMPT_REGISTER_USER_TITLE_TEMPLATE: String =
        "註冊 __BBSNAME__  的驗證連結 (Registering __BBSNAME_EN__ Verification Link)".into();
    ATTEMPT_REGISTER_USER_TITLE: String =
        "註冊 新批踢踢 的驗證連結 (Registering NeoPTT Verification Link)".into();
    ATTEMPT_REGISTER_USER_TEMPLATE: String = "docs/etc/attemptregister.template".into();
    ATTEMPT_REGISTER_USER_TEMPLATE_CONTENT: String = "__EMAIL__, __USER__, __URL__".into();
    EXPIRE_ATTEMPT_REGISTER_USER_EMAIL_TS: isize = 300;
    EXPIRE_ATTEMPT_REGISTER_USER_EMAIL_TS_DURATION: Duration = Duration::from_secs(300);

    ATTEMPT_LOGIN_TITLE_TEMPLATE: String =
        "登入 __BBSNAME__ 的驗證碼 (Login __BBSNAME_EN__ Verification Code)".into();
    ATTEMPT_LOGIN_TITLE: String = "登入 新批踢踢 的驗證碼 (Login NeoPTT Verification Code)".into();
    ATTEMPT_LOGIN_TEMPLATE: String = "docs/etc/attemptlogin.template".into();
    ATTEMPT_LOGIN_TEMPLATE_CONTENT: String = "__USER__, __TOKEN__".into();
    EXPIRE_ATTEMPT_LOGIN_EMAIL_TS: isize = 300;
    EXPIRE_ATTEMPT_LOGIN_EMAIL_TS_DURATION: Duration = Duration::from_secs(300);

    EXPIRE_USER_ID_EMAIL_IS_SET_NANO_TS: NanoTS = NanoTS(100 * 86400 * 1_000_000_000);
    EXPIRE_USER_EMAIL_IS_SET_NANO_TS: NanoTS = NanoTS(86400 * 1_000_000_000);
    EXPIRE_USER_ID_EMAIL_IS_NOT_SET_NANO_TS: NanoTS = NanoTS(300 * 1_000_000_000);
    EXPIRE_USER_EMAIL_IS_NOT_SET_NANO_TS: NanoTS = NanoTS(300 * 1_000_000_000);

    EXPIRE_OIDC_AUTH_REQUEST_TS: isize = 300;
    EXPIRE_OIDC_AUTH_REQUEST_TS_DURATION: Duration = Duration::from_secs(300);

    IS_2FA: bool = true;
    MAX_2FA_TOKEN: i64 = 1_000_000;
    MAX_2FA_TOKEN_STR_PROMPT: String = "%06d".into();
    /// The most attempts of a user within `EXPIRE_ATTEMPT_LOGIN_EMAIL_TS`.
    MAX_2FA_ATTEMPT: i64 = 5;

    /// The most requests of a client ip to the login and register apis within the window.
    AUTH_RATE_LIMIT_PER_IP: i64 = 30;
    AUTH_RATE_LIMIT_WINDOW_TS_DURATION: Duration = Duration::from_secs(5 * 60);

    BIG5_TO_UTF8: String = "types/uao250-b2u.big5.txt".into();
    UTF8_TO_BIG5: String = "types/uao250-u2b.big5.txt".into();
    AMBCJK: String = "types/ambcjk.big5.txt".into();

    TIME_LOCATION: String = "Asia/Taipei".into();

    IS_CARRIAGE_RETURN: bool = true;

    IS_ALL_GUEST: bool = false;

    PTTWEB_HOTBOARD_URL: String =
        "http://localhost:3457/static/ptt_cc_websites/bbs/HotBoards.html".into();
    /// Without `bbs/`, `man/` and `cls/`.
    PTTWEB_BASE_URL: String = "http://localhost:3457/static/ptt_cc_websites".into();

    EXPIRE_HTTP_REQUEST_TS: isize = 10;

    MAX_POPULAR_BOARDS: isize = 128;

    BRDNAME_WHITE_LIST_MAP_FILENAME: String = "".into();
    BRDNAME_BLACK_LIST_MAP_FILENAME: String = "".into();

    SLEEP_RETRY_LOAD_POPULAR_BOARDS_TS: isize = 3600;
    SLEEP_RETRY_LOAD_POPULAR_BOARDS_TS_DURATION: Duration = Duration::from_secs(3600);
    SLEEP_RETRY_LOAD_GENERAL_ARTICLES_TS: isize = 3600;
    SLEEP_RETRY_LOAD_GENERAL_ARTICLES_TS_DURATION: Duration = Duration::from_secs(3600);
    SLEEP_RETRY_LOAD_ARTICLE_DETAILS_TS: isize = 3600;
    SLEEP_RETRY_LOAD_ARTICLE_DETAILS_TS_DURATION: Duration = Duration::from_secs(3600);

    LEMMY_PREFIX: String = "http://localhost:8536/api/v4".into();
    PTTBBS_LEMMY_PREFIX: String = "http://localhost:8537/api/v4".into();
    LEMMY_ADMIN: String = "SYSOP".into();
    LEMMY_ADMIN_PASSWORD: String = "1234567890".into();
}
