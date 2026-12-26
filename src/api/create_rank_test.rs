use super::testinit::{TEST_IP, deserialize_user_detail_and_update_db_for_test, setup_test};
use super::*;
use crate::go_test;
use crate::pttbbs::bbs::{BoardSummary, Userec};
use crate::pttbbs::ptttype::BRD_OVER18;
use crate::schema::{ArticleSummary, get_article_summary, update_article_summaries};
use crate::testutil::block_on;
use crate::testutil::fixture::api_var;
use crate::types::NanoTS;

async fn store_board(change: impl FnOnce(&mut BoardSummary)) {
    let mut board = api_var("testBoardSummaryWhoAmI_b");
    change(&mut board);
    let user_id = "SYSOP".into();
    let boards = [Some(board)];
    let stored =
        deserialize_user_boards_and_update_db(&user_id, &boards, NanoTS(123456890000000000));
    stored.await.unwrap();
}

async fn store_article() {
    let article = ArticleSummary {
        bboard_id: "10_WhoAmI".into(),
        article_id: "1VrooM21".into(),
        owner: "test".into(),
        ..Default::default()
    };
    update_article_summaries(&[article], NanoTS(1234567890000000000))
        .await
        .unwrap();
}

async fn rank(user: &UserInfo, rank: isize) -> ApiResult<CreateRankResult> {
    let params = CreateRankParams { rank };
    let path = CreateRankPath {
        fboard_id: "WhoAmI".into(),
        farticle_id: "M.1607937174.A.081".into(),
    };
    create_rank(TEST_IP, user, &params, &path, &Context::default()).await
}

async fn shown_rank(user: &UserInfo) -> isize {
    let path = GetArticleDetailPath {
        fboard_id: "WhoAmI".into(),
        farticle_id: "M.1607937174.A.081".into(),
    };
    let params = GetArticleDetailParams::default();
    let shown = get_article_detail(TEST_IP, user, &params, &path, &Context::default()).await;
    shown.unwrap().rank
}

#[test]
fn test_create_rank() {
    let t = go_test!("TestCreateRank");
    let _state = setup_test();
    block_on(async {
        let sysop = api_var("testUserSYSOP_b");
        deserialize_user_detail_and_update_db_for_test(&sysop, NanoTS(123456890000000000)).await;
        for user_id in ["SYSOP1", "SYSOP2", "SYSOP3"] {
            let user = Userec {
                uuser_id: user_id.into(),
                username: user_id.into(),
                ..api_var("testUserChhsiao123_b")
            };
            deserialize_user_detail_and_update_db_for_test(&user, NanoTS(123456891000000000)).await;
        }
        store_board(|_| ()).await;
        store_article().await;
    });

    let refused = [
        ("invalid rank", "SYSOP", 1000000000, 400, ERR_INVALID_PARAMS),
        ("guest cannot do rank", "guest", 1, 403, ERR_INVALID_USER),
        ("owner cannot do rank", "test", 1, 403, ERR_INVALID_USER),
    ];
    for (name, user_id, new_rank, status_code, error) in refused {
        t.run_async(name, async {
            let got = rank(&UserInfo::new(user_id.into(), true), new_rank).await;
            assert_eq!(got, Err(Failure::new(status_code, error)));
        });
    }
    let accepted = [
        ("SYSOP", 1, 1),
        ("SYSOP", -1, -1),
        ("SYSOP1", 1, 0),
        ("SYSOP2", 1, 1),
        ("SYSOP3", 1, 2),
    ];
    for (user_id, new_rank, total) in accepted {
        t.run_async("", async {
            let user = UserInfo::new(user_id.into(), true);
            let got = rank(&user, new_rank).await;
            let want = CreateRankResult {
                rank: total,
                token_user: user_id.into(),
            };
            assert_eq!(got, Ok(want));
            assert_eq!(shown_rank(&user).await, total);
        });
    }
}

#[test]
fn test_create_rank_board_not_readable() {
    let _t = go_test!("TestCreateRank_boardNotReadable");
    let _state = setup_test();
    block_on(async {
        let user = api_var("testUserChhsiao123_b");
        deserialize_user_detail_and_update_db_for_test(&user, NanoTS(123456891000000000)).await;
        store_board(|board| board.brd_attr = BRD_OVER18).await;
        store_article().await;

        // no over-18 cookie.
        let got = rank(&UserInfo::new("chhsiao123".into(), false), 1).await;
        assert_eq!(got, Err(Failure::new(403, ERR_PERM_BOARD_READ_NOT_OVER18)));

        // the rank must not be recorded.
        let article = get_article_summary(&"10_WhoAmI".into(), &"1VrooM21".into()).await;
        assert_eq!(article.unwrap().unwrap().rank, 0);
    });
}
