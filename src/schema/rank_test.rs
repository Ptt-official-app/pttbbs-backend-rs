use super::testinit::setup_test;
use super::*;
use crate::db::ERR_NO_DOCUMENTS;
use crate::go_test;
use crate::gocompat::Slice;
use crate::testutil::block_on;
use crate::types::NanoTS;

#[test]
fn test_update_rank() {
    let t = go_test!("TestUpdateRank");
    let _state = setup_test();
    let (first, second) = (NanoTS(1234567890000000000), NanoTS(1234567890000000001));
    let cases = [
        ("test_owner", 1, first, Ok(0), 1),
        ("test_owner", 1, first, Err(ERR_NO_DOCUMENTS), 1),
        ("test_owner", -1, second, Ok(1), -1),
        ("test_owner1", 1, first, Ok(0), 0),
        ("test_owner2", 1, first, Ok(0), 1),
        ("test_owner3", 1, first, Ok(0), 2),
        ("test_owner4", 1, first, Ok(0), 3),
        ("test_owner4", -1, second, Ok(1), 1),
    ];
    for (owner_id, rank, update_nano_ts, expected_orig, expected_total) in cases {
        t.run_async("", async {
            let (board, article) = ("test_board".into(), "test_article".into());
            let orig = update_rank(&board, &article, &owner_id.into(), rank, update_nano_ts).await;
            assert_eq!(orig, expected_orig);
            assert_eq!(sum_rank(&board, &article).await, Ok(expected_total));
        });
    }
}

#[test]
fn test_sum_rank_by_board_id() {
    let t = go_test!("TestSumRankByBoardID");
    let _state = setup_test();
    let ranks = [
        ("test_article", [1, 1, -1, 1]),
        ("test_article1", [-1, -1, -1, 1]),
        ("test_article2", [1, 1, 1, 1]),
    ];
    let owners = ["test_owner1", "test_owner2", "test_owner3", "test_owner4"];
    block_on(async {
        for (article_id, ranks) in ranks {
            for (owner_id, rank) in owners.into_iter().zip(ranks) {
                let (board, article) = ("test_board".into(), article_id.into());
                let owner = owner_id.into();
                update_rank(&board, &article, &owner, rank, NanoTS(1234567890000000000))
                    .await
                    .unwrap();
            }
        }
    });

    let sum = |article_id: &str, rank| RankAgged {
        bboard_id: "test_board".into(),
        article_id: article_id.into(),
        rank,
    };
    let sums = [
        sum("test_article", 2),
        sum("test_article1", -2),
        sum("test_article2", 4),
    ];
    let some = vec!["test_article1".into(), "test_article2".into()].into();
    for (article_ids, expected) in [(Slice::nil(), &sums[..]), (some, &sums[1..])] {
        t.run_async("", async {
            let got = sum_rank_by_board_id(&"test_board".into(), &article_ids).await;
            let mut got = got.unwrap();
            got.sort_by(|a, b| a.article_id.cmp(&b.article_id));
            assert_eq!(got[..], *expected);
        });
    }
}

#[test]
fn nothing_is_summed_without_articles() {
    let _state = setup_test();
    block_on(async {
        let (board, article) = ("test_board".into(), "test_article".into());
        update_rank(&board, &article, &"test_owner".into(), 1, NanoTS(1))
            .await
            .unwrap();
        let got = sum_rank_by_board_id(&board, &vec![].into()).await;
        assert_eq!(got, Ok(Slice::nil()));
        assert_eq!(sum_rank(&board, &"unknown".into()).await, Ok(0));
    });
}

#[test]
#[should_panic(expected = "interface conversion")]
fn a_sum_of_ranks_beyond_int32_panics() {
    let _state = setup_test();
    block_on(async {
        let (board, article) = ("test_board".into(), "test_article".into());
        for owner_id in ["test_owner1", "test_owner2"] {
            let max = i32::MAX as isize;
            update_rank(&board, &article, &owner_id.into(), max, NanoTS(1))
                .await
                .unwrap();
        }
        let _ = sum_rank(&board, &article).await;
    });
}

#[test]
#[should_panic(expected = "interface conversion")]
fn a_sum_of_the_ranks_of_an_article_beyond_int32_panics() {
    let _state = setup_test();
    block_on(async {
        let (board, article) = ("test_board".into(), "test_article".into());
        for owner_id in ["test_owner1", "test_owner2"] {
            let min = i32::MIN as isize;
            update_rank(&board, &article, &owner_id.into(), min, NanoTS(1))
                .await
                .unwrap();
        }
        let _ = sum_rank_by_board_id(&board, &Slice::nil()).await;
    });
}
