use super::config_vars::*;
use crate::configutil::CONFIG;
use crate::gocompat::error::Result;
use crate::load_config;

const CONFIG_PREFIX: &str = "pttbbs-backend:dbcs";

pub fn init_config() -> Result<()> {
    load_config!(
        CONFIG,
        CONFIG_PREFIX =>
        COMMENT_STEP_DIFF_NANO_TS,
        COMMENT_STEP_DIFF2_NANO_TS,
    );
    Ok(())
}
