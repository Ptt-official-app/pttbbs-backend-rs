use super::{REDIS_TIMEOUT_MILLI_TS, TIMEOUT_MILLI_TS};
use crate::configutil::CONFIG;
use crate::gocompat::error::Result;
use crate::load_config;

const CONFIG_PREFIX: &str = "pttbbs-backend:db";

pub fn init_config() -> Result<()> {
    load_config!(CONFIG, CONFIG_PREFIX => TIMEOUT_MILLI_TS, REDIS_TIMEOUT_MILLI_TS);
    Ok(())
}
