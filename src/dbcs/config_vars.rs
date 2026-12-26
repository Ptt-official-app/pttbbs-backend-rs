use crate::config_vars;
use crate::types::{NanoTS, TS_TO_NANO_TS};

config_vars! {
    COMMENT_STEP_DIFF_NANO_TS: NanoTS = NanoTS(2 * 60 * TS_TO_NANO_TS.0);
    COMMENT_STEP_DIFF2_NANO_TS: NanoTS = NanoTS(2 * 86400 * TS_TO_NANO_TS.0);
}
