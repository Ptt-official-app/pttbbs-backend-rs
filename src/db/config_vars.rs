use crate::config_vars;
use crate::gocompat::Duration;

config_vars! {
    TIMEOUT_MILLI_TS: Duration = Duration(10_000);
    REDIS_TIMEOUT_MILLI_TS: Duration = Duration(10);
}
