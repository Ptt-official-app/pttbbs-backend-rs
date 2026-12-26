use crate::configutil::{ConfigValue, Viper};
use crate::{go_newtype, go_string_type};

go_newtype! {
    #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct ServiceMode(pub String);
}

go_string_type!(ServiceMode);

/// The client secret is always `test_client_secret`, and the log level is INFO.
pub const DEV: &str = "DEV";
/// The log level is WARN.
pub const STAGING: &str = "STAGING";
/// The log level is WARN.
pub const PRODUCTION: &str = "PRODUCTION";
/// The log level is INFO.
pub const INFO: &str = "INFO";
/// The log level is DEBUG.
pub const DEBUG: &str = "DEBUG";
pub const TEST: &str = "TEST";

impl ConfigValue for ServiceMode {
    fn from_viper(viper: &Viper, prefix: &str, idx: &str) -> Option<Self> {
        viper.get_string(prefix, idx).map(ServiceMode)
    }
}
