use super::*;
use crate::testutil::config::assert_loads_like_go;

#[test]
fn the_config_is_loaded_like_go() {
    assert_loads_like_go("schema", init_config, config_vars, reset_config_vars);
}
