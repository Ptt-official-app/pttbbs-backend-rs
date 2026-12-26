use super::rune::read_big5_tables;
use super::*;
use crate::testutil::config::assert_loads_like_go;

#[test]
fn the_config_is_loaded_like_go() {
    assert_loads_like_go(
        "types",
        || {
            init_config()?;
            // init_config reads the tables only once in a process, and Go was started for each file.
            read_big5_tables(&BIG5_TO_UTF8.get(), &UTF8_TO_BIG5.get()).map(drop)
        },
        config_vars,
        reset_config_vars,
    );
}
