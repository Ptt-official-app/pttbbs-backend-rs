use super::GRPC_HOST;
use crate::configutil::CONFIG;
use crate::gocompat::error::Result;
use crate::load_config;

const CONFIG_PREFIX: &str = "pttbbs-backend:boardd";

pub fn init_config() -> Result<()> {
    load_config!(CONFIG, CONFIG_PREFIX => GRPC_HOST);
    Ok(())
}
