use crate::gocompat::Duration;
use crate::types::{NanoTS, TS_TO_NANO_TS};

pub const N_FIRST_COMMENTS: usize = 10;
pub const COMMENT_STEP_DURATION: Duration = Duration(1_000_000);
pub const REPLY_STEP_NANO_TS: NanoTS = NanoTS(100_000);
pub const DELETE_STEP_NANO_TS: NanoTS = NanoTS(10_000);
pub const COMMENT_STEP_NANO_TS: NanoTS = NanoTS(1_000_000);
pub const COMMENT_EXCEED_NANO_TS: NanoTS = NanoTS(1_000);
pub const COMMENT_BACKWARD_OFFSET_NANO_TS: NanoTS = NanoTS(900_000_000);
pub const COMMENT_DIFF_ALIGN_END_NANO_TS: NanoTS = NanoTS(60 * TS_TO_NANO_TS.0);
pub const COMMENT_DIFF2_ALIGN_END_NANO_TS: NanoTS = NanoTS(86400 * TS_TO_NANO_TS.0);

pub const DEFAULT_LINE_BYTES: usize = 200;

pub const LEN_OLD_RECOMMEND_DATE: usize = "MM/DD".len();
pub const LEN_RECOMMEND_DATE: usize = "MM/DD HH:mm".len();
pub const LEN_EDIT_DATE_TIME: usize = "MM/DD/YYYY HH:mm:ss".len();

pub const ONE_YEAR_OFFSET_NANO_TS: NanoTS = NanoTS(365 * 86400 * TS_TO_NANO_TS.0);

pub const N_LINES_PER_CONTENT_BLOCK: usize = 50;

pub const MAX_COMMENT_BYTES: usize = 81;
