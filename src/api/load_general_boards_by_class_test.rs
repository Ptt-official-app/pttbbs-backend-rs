use super::load_general_boards_test::{
    INVALID_LIMITS, sysop_reads_test1_and_test2, test1_and_test2,
};
use super::testinit::setup_test;
use super::*;
use crate::go_test;
use crate::testutil::block_on;

#[test]
fn test_load_general_boards_by_class() {
    let t = go_test!("TestLoadGeneralBoardsByClass");
    let _state = setup_test();
    block_on(sysop_reads_test1_and_test2());

    t.run_async("", async {
        let user = UserInfo::new("SYSOP".into(), true);
        let params = LoadGeneralBoardsParams {
            max: DEFAULT_MAX_LIST,
            ..Default::default()
        };
        let c = Context::default();
        let got = load_general_boards_by_class("localhost", &user, &params, &c).await;
        let want = LoadGeneralBoardsResult {
            list: test1_and_test2().map(Some).to_vec().into(),
            next_idx: "vFSt-Q@test3".into(),
            token_user: "SYSOP".into(),
        };
        assert_eq!(got, Ok(want));
    });
}

#[test]
fn an_invalid_limit_is_refused() {
    let user = UserInfo::new("SYSOP".into(), true);
    for max in INVALID_LIMITS {
        let params = LoadGeneralBoardsParams {
            max,
            ..Default::default()
        };
        let c = Context::default();
        let got = block_on(load_general_boards_by_class(
            "localhost",
            &user,
            &params,
            &c,
        ));
        assert_eq!(got, Err(Failure::new(400, ERR_INVALID_LIMIT)), "{max}");
    }
}
