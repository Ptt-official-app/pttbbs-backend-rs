use crate::configutil::ConfigSource;
use crate::gocompat::error::Result;

pub static CONFIG: ConfigSource = ConfigSource::new();

pub fn init_viper(filename: &str) -> Result<()> {
    CONFIG.read(filename, &["/etc/go-pttbbs", "."])
}
