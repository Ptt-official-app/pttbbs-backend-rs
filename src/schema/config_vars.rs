use crate::config_vars;
use crate::gocompat::Duration;

config_vars! {
    MONGO_HOST: String = "localhost".into();
    MONGO_PORT: isize = 27017;
    MONGO_DBNAME: String = "devptt".into();
    MONGO_PROTOCOL: String = "mongodb".into();

    MAX_COMMENT_BLOCK: isize = 20;
    MAX_COMMENT_SUMMARY_BLOCK: isize = 50;

    REDIS_HOST: String = "localhost:6379".into();
    REDIS_TIMEOUT_MILLI_TS: Duration = Duration(10);
}
