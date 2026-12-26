use super::init_config;
use super::testinit::set_is_test;
use crate::go_test;

#[test]
fn test_init_config() {
    let t = go_test!("TestInitConfig");
    let _state = set_is_test();

    t.run("", || init_config().unwrap());
}
