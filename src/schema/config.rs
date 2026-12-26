use super::config_vars::*;
use crate::configutil::CONFIG;
use crate::gocompat::error::Result;
use crate::load_config;

const CONFIG_PREFIX: &str = "pttbbs-backend:schema";

pub fn init_config() -> Result<()> {
    load_config!(
        CONFIG,
        CONFIG_PREFIX =>
        MONGO_HOST,
        MONGO_PORT,
        MONGO_DBNAME,
        MONGO_PROTOCOL,
        REDIS_HOST,
        REDIS_TIMEOUT_MILLI_TS,
    );
    Ok(())
}
