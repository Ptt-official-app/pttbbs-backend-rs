use crate::config_vars;

config_vars! {
    QUEUE_SIZE: isize = 4096;
    WORKER_NUM: isize = 2;
    #[allow(non_upper_case_globals)]
    WORKER_NUM_i64: i64 = 2;
}
