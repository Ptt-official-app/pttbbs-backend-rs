use std::sync::Arc;
use std::time::Duration;

use super::load_general_boards_test::sysop_reads_test1_and_test2;
use super::testinit::setup_test;
use super::*;
use crate::apitypes::BoardSummary;
use crate::boardd::{
    self, Board, BoardService, ContentReply, ContentRequest, HotboardReply, HotboardRequest,
    ListReply, ListRequest,
};
use crate::go_test;
use crate::gocompat::error::Error;
use crate::pttbbs::ptttype::{Bid, BrdAttr, NBRD_BOARD};
use crate::testutil::block_on;
use crate::utils::grpc::Reply;

#[test]
fn test_load_popular_boards() {
    let t = go_test!("TestLoadPopularBoards");
    let _state = setup_test();
    block_on(sysop_reads_test1_and_test2());

    t.run_async("", async {
        let user = UserInfo::new("SYSOP".into(), true);
        let c = Context::default();
        let got = load_popular_boards("localhost", &user, &NoParams {}, &c).await;

        let board = |brdname: &str, title: &str, brd_attr, gid, bid, fav| {
            Some(BoardSummary {
                fboard_id: brdname.into(),
                brdname: brdname.into(),
                title: title.into(),
                brd_attr: BrdAttr(brd_attr),
                board_type: "◎".into(),
                category: "嘰哩".into(),
                bms: Vec::new().into(),
                stat_attr: NBRD_BOARD,
                gid: Bid(gid),
                bid: Bid(bid),
                fav,
                url: format!("/board/{brdname}/articles"),
                ..Default::default()
            })
        };
        let list = [
            board("WhoAmI", "呵呵，猜猜我是誰！", 0, 5, 10, false),
            board("SYSOP", "站長好!", 32, 2, 1, true),
            board("Note", "動態看板及歌曲投稿", 0, 5, 8, true),
        ];
        let want = LoadPopularBoardsResult {
            list: list.into_iter().flatten().collect(),
            token_user: "SYSOP".into(),
        };
        assert_eq!(got, Ok(want));
    });
}

/// boardd with this answer.
pub struct HotBoards(pub Result<Vec<Board>, Error>);

impl BoardService for HotBoards {
    fn hotboard(&self, _: HotboardRequest, _: Option<Duration>) -> Reply<'_, HotboardReply> {
        let reply = self.0.clone().map(|boards| HotboardReply { boards });
        Box::pin(async { reply })
    }

    fn list(&self, _: ListRequest, _: Option<Duration>) -> Reply<'_, ListReply> {
        unreachable!()
    }

    fn content(&self, _: ContentRequest, _: Option<Duration>) -> Reply<'_, ContentReply> {
        unreachable!()
    }
}

#[test]
fn a_failure_of_boardd_has_the_status_500() {
    let _state = setup_test();
    let error = Error::new("boardd is down");
    let _boardd = boardd::replace_cli(Arc::new(HotBoards(Err(error.clone()))));
    let user = UserInfo::new("SYSOP".into(), true);
    let c = Context::default();
    let got = block_on(load_popular_boards("localhost", &user, &NoParams {}, &c));
    assert_eq!(got, Err(Failure::new(500, error)));
}

#[test]
#[should_panic(expected = "invalid bboardID: ")]
fn a_hot_board_without_a_bid_has_no_id_and_panics() {
    let _state = setup_test();
    let board = Board {
        name: "WhoAmI".into(),
        title: "title".into(),
        ..Default::default()
    };
    let _boardd = boardd::replace_cli(Arc::new(HotBoards(Ok(vec![board]))));
    let user = UserInfo::new("SYSOP".into(), true);
    let c = Context::default();
    let _ = block_on(load_popular_boards("localhost", &user, &NoParams {}, &c));
}
