use super::config_vars::*;
use super::consts::{TEMPLATE_BBSNAME, TEMPLATE_BBSNAME_EN, TIMEZONE};
use super::rune::init_big5;
use crate::configutil::{CONFIG, Global};
use crate::gocompat::Duration;
use crate::gocompat::error::{Result, read_file};
use crate::gocompat::gostring::decode_utf8;
use crate::gocompat::time::load_location;
use crate::load_config;

const CONFIG_PREFIX: &str = "pttbbs-backend:types";

pub fn init_config() -> Result<()> {
    config();
    post_config()
}

fn config() {
    load_config!(CONFIG, CONFIG_PREFIX =>
        SERVICE_MODE,
        HTTP_SCHEME,
        HTTP_HOST,
        METRICS_HOST,
        URL_PREFIX,
        GO_PTTBBS_PREFIX,
        FRONTEND_PREFIX,
        FRONTEND_LOGIN_URL,
        FRONTEND_INIT_URL,
        FRONTEND_ERR_URL,
        API_PREFIX,
        REGISTER_USER_URL,
        ZK_PREFIX,
        ZK_RESPONSE_HEADER_TIMEOUT_TS,
        EMAIL_URL,
        OIDC_OP_KEY,
        OIDC_OP_KEY_ID,
        OIDC_OP_POST_LOGOUT_URL,
        OIDC_OP_ISSUER,
        OIDC_OP_IS_ALLOW_HTTP,
        OIDC_OP_SIGNING_KEY_FILE,
        PTTSYSOP,
        BBSNAME,
        BBSNAME_EN,
        SENDER_SUFFIX,
        STATIC_DIR,
        ALLOW_ORIGINS,
        BLOCKED_REFERERS,
        TRUSTED_PROXIES,
        IS_ALLOW_CROSSDOMAIN,
        TOKEN_COOKIE_SUFFIX,
        CSRF_SECRET,
        CSRF_TOKEN,
        CSRF_TOKEN_TS,
        ACCESS_TOKEN_NAME,
        ACCESS_TOKEN_EXPIRE_TS,
        ACCESS_TOKEN_SECRET,
        REFRESH_TOKEN_EXPIRE_TS,
        REFRESH_TOKEN_SECRET,
        IS_OVER_18_NAME,
        IS_OVER_18_VALUE,
        EMAIL_TOKEN_NAME,
        EMAIL_FROM,
        EMAIL_SERVER,
        EMAILTOKEN_TITLE_TEMPLATE,
        EMAILTOKEN_TEMPLATE,
        IDEMAILTOKEN_TITLE_TEMPLATE,
        IDEMAILTOKEN_TEMPLATE,
        ATTEMPT_REGISTER_USER_TITLE_TEMPLATE,
        ATTEMPT_REGISTER_USER_TEMPLATE,
        ATTEMPT_LOGIN_TITLE_TEMPLATE,
        ATTEMPT_LOGIN_TEMPLATE,
        EXPIRE_USER_ID_EMAIL_IS_SET_NANO_TS,
        EXPIRE_USER_EMAIL_IS_SET_NANO_TS,
        EXPIRE_USER_ID_EMAIL_IS_NOT_SET_NANO_TS,
        EXPIRE_USER_EMAIL_IS_NOT_SET_NANO_TS,
        EXPIRE_ATTEMPT_REGISTER_USER_EMAIL_TS,
        IS_2FA,
        MAX_2FA_TOKEN,
        MAX_2FA_TOKEN_STR_PROMPT,
        MAX_2FA_ATTEMPT,
        AUTH_RATE_LIMIT_PER_IP,
        BIG5_TO_UTF8,
        UTF8_TO_BIG5,
        AMBCJK,
        TIME_LOCATION,
        IS_CARRIAGE_RETURN,
        IS_ALL_GUEST,
        PTTWEB_HOTBOARD_URL,
        PTTWEB_BASE_URL,
        EXPIRE_HTTP_REQUEST_TS,
        MAX_POPULAR_BOARDS,
        BRDNAME_WHITE_LIST_MAP_FILENAME,
        BRDNAME_BLACK_LIST_MAP_FILENAME,
        SLEEP_RETRY_LOAD_POPULAR_BOARDS_TS,
        SLEEP_RETRY_LOAD_GENERAL_ARTICLES_TS,
        SLEEP_RETRY_LOAD_ARTICLE_DETAILS_TS,
        LEMMY_PREFIX,
        PTTBBS_LEMMY_PREFIX,
        LEMMY_ADMIN,
        LEMMY_ADMIN_PASSWORD,
    );
}

fn post_config() -> Result<()> {
    TIMEZONE.set(load_location(&TIME_LOCATION.get())?);

    set_duration(&CSRF_TOKEN_TS_DURATION, &CSRF_TOKEN_TS);
    set_duration(&ACCESS_TOKEN_EXPIRE_TS_DURATION, &ACCESS_TOKEN_EXPIRE_TS);
    set_duration(&REFRESH_TOKEN_EXPIRE_TS_DURATION, &REFRESH_TOKEN_EXPIRE_TS);
    replace_templates()?;
    set_duration(
        &EXPIRE_ATTEMPT_REGISTER_USER_EMAIL_TS_DURATION,
        &EXPIRE_ATTEMPT_REGISTER_USER_EMAIL_TS,
    );
    set_duration(
        &SLEEP_RETRY_LOAD_POPULAR_BOARDS_TS_DURATION,
        &SLEEP_RETRY_LOAD_POPULAR_BOARDS_TS,
    );
    set_duration(
        &SLEEP_RETRY_LOAD_GENERAL_ARTICLES_TS_DURATION,
        &SLEEP_RETRY_LOAD_GENERAL_ARTICLES_TS,
    );
    set_duration(
        &SLEEP_RETRY_LOAD_ARTICLE_DETAILS_TS_DURATION,
        &SLEEP_RETRY_LOAD_ARTICLE_DETAILS_TS,
    );
    init_big5()
}

fn set_duration(duration: &Global<Duration>, seconds: &Global<isize>) {
    duration.set(Duration::from_secs(seconds.get() as i64));
}

fn replace_templates() -> Result<()> {
    EMAILTOKEN_TITLE.set(replace_template(&EMAILTOKEN_TITLE_TEMPLATE.get()));
    load_template(&EMAILTOKEN_TEMPLATE_CONTENT, &EMAILTOKEN_TEMPLATE)?;

    // Go passes the title of the contact email here, so the identity email gets that title and
    // IDEMAILTOKEN_TITLE_TEMPLATE has no effect.
    IDEMAILTOKEN_TITLE_TEMPLATE.set(EMAILTOKEN_TITLE_TEMPLATE.get());
    IDEMAILTOKEN_TITLE.set(replace_template(&IDEMAILTOKEN_TITLE_TEMPLATE.get()));
    load_template(&IDEMAILTOKEN_TEMPLATE_CONTENT, &IDEMAILTOKEN_TEMPLATE)?;

    ATTEMPT_REGISTER_USER_TITLE.set(replace_template(
        &ATTEMPT_REGISTER_USER_TITLE_TEMPLATE.get(),
    ));
    load_template(
        &ATTEMPT_REGISTER_USER_TEMPLATE_CONTENT,
        &ATTEMPT_REGISTER_USER_TEMPLATE,
    )?;

    ATTEMPT_LOGIN_TITLE.set(replace_template(&ATTEMPT_LOGIN_TITLE_TEMPLATE.get()));
    load_template(&ATTEMPT_LOGIN_TEMPLATE_CONTENT, &ATTEMPT_LOGIN_TEMPLATE)
}

fn load_template(content: &Global<String>, filename: &Global<String>) -> Result<()> {
    let template = read_file(&filename.get())?;
    content.set(replace_template(&decode_utf8(&template)));
    Ok(())
}

fn replace_template(template: &str) -> String {
    template
        .replace(TEMPLATE_BBSNAME, &BBSNAME.get())
        .replace(TEMPLATE_BBSNAME_EN, &BBSNAME_EN.get())
}
