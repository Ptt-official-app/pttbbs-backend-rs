use super::config_vars::*;
use crate::configutil::CONFIG;
use crate::gocompat::error::Result;
use crate::load_config;

const CONFIG_PREFIX: &str = "pttbbs-backend:queue";

pub fn init_config() -> Result<()> {
    load_config!(CONFIG, CONFIG_PREFIX => QUEUE_SIZE, WORKER_NUM);
    WORKER_NUM_i64.set(WORKER_NUM.get() as i64);
    Ok(())
}
