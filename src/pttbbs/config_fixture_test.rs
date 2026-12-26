use super::{api, types};
use crate::testutil::config::assert_loads_like_go;

#[test]
fn the_api_config_is_loaded_like_go() {
    assert_loads_like_go(
        "go-pttbbs/api",
        api::init_config,
        api::config_vars,
        api::reset_config_vars,
    );
}

#[test]
fn the_types_config_is_loaded_like_go() {
    assert_loads_like_go(
        "go-pttbbs/types",
        types::init_config,
        types::config_vars,
        types::reset_config_vars,
    );
}
