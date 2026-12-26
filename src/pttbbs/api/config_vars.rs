use crate::gocompat::error::Result;
use crate::gocompat::{Bytes, Duration};
use crate::pttbbs::configutil::CONFIG;
use crate::{config_vars, load_config};

const CONFIG_PREFIX: &str = "go-pttbbs:api";

config_vars! {
    JWT_ISSUER: String = "go-pttbbs".into();
    GUEST: String = "guest".into();

    JWT_SECRET: Bytes = "jwt_secret".into();
    JWT_TOKEN_EXPIRE_TS: isize = 86400;
    JWT_TOKEN_EXPIRE_DURATION: Duration = Duration::from_secs(86400);

    EMAIL_JWT_SECRET: Bytes = "email_jwt_secret".into();
    EMAIL_JWT_TOKEN_EXPIRE_TS: isize = 60 * 15;
    EMAIL_JWT_TOKEN_EXPIRE_DURATION: Duration = Duration::from_secs(60 * 15);

    REFRESH_JWT_CLAIM_TYPE: String = "refresh".into();
    REFRESH_JWT_SECRET: Bytes = "refresh_jwt_secret".into();
    REFRESH_JWT_TOKEN_EXPIRE_TS: isize = 86400 * 7;
    REFRESH_JWT_TOKEN_EXPIRE_DURATION: Duration = Duration::from_secs(86400 * 7);
}

pub fn init_config() -> Result<()> {
    load_config!(CONFIG, CONFIG_PREFIX =>
        JWT_ISSUER,
        GUEST,
        JWT_SECRET,
        JWT_TOKEN_EXPIRE_TS,
        EMAIL_JWT_SECRET,
        EMAIL_JWT_TOKEN_EXPIRE_TS,
        REFRESH_JWT_CLAIM_TYPE,
        REFRESH_JWT_SECRET,
        REFRESH_JWT_TOKEN_EXPIRE_TS,
    );
    let seconds = |ts: isize| Duration::from_secs(ts as i64);
    JWT_TOKEN_EXPIRE_DURATION.set(seconds(JWT_TOKEN_EXPIRE_TS.get()));
    EMAIL_JWT_TOKEN_EXPIRE_DURATION.set(seconds(EMAIL_JWT_TOKEN_EXPIRE_TS.get()));
    REFRESH_JWT_TOKEN_EXPIRE_DURATION.set(seconds(REFRESH_JWT_TOKEN_EXPIRE_TS.get()));
    Ok(())
}
