use super::articles_testinit::*;
use super::testinit::setup_test;
use super::*;
use crate::apitypes::ArticleSummary;
use crate::go_test;
use crate::gocompat::Slice;
use crate::schema::{USER_BOARD_C, UserReadBoard};
use crate::testutil::block_on;
use crate::types::{NanoTS, Time8, now_nano_ts};

fn path() -> LoadGeneralArticlesPath {
    LoadGeneralArticlesPath {
        fboard_id: "WhoAmI".into(),
    }
}

async fn load(params: &LoadGeneralArticlesParams) -> ApiResult<LoadGeneralArticlesResult> {
    let (user, c) = (login_user("SYSOP"), Context::default());
    load_general_articles(REMOTE_ADDR, &user, params, &path(), &c).await
}

#[test]
fn test_load_general_articles() {
    let t = go_test!("TestLoadGeneralArticles");
    let _state = setup_test();
    block_on(async {
        store_users_and_boards().await;
        mark_read("SYSOP", WHO_AM_I, "1VtWRel9", Time8(1608386300)).await;
        mark_read("SYSOP", WHO_AM_I, "19bWBI4Z", Time8(1234567990)).await;
        store_posts("WhoAmI", WHO_AM_I, false).await;
    });
    let of_sysop = |article| ArticleSummary {
        token_user: "SYSOP".into(),
        deletable: true,
        ..article
    };
    let and_then = ArticleSummary {
        read: true,
        ..of_sysop(and_then())
    };
    let everything = [
        ArticleSummary {
            editable: true,
            ..of_sysop(summary(
                "M.1608388506.A.85D",
                "1608388506@1VtW-QXT",
                1608386280,
                9,
                "SYSOP",
                "所以特殊字真的是有綠色的∼",
                "閒聊",
            ))
        },
        ArticleSummary {
            editable: true,
            read: true,
            ..of_sysop(summary(
                "M.1608386280.A.BC9",
                "1608386280@1VtWRel9",
                1608386280,
                9,
                "SYSOP",
                "測試一下特殊字～",
                "心得",
            ))
        },
        of_sysop(new_book()),
        of_sysop(summary(
            "M.1607202240.A.30D",
            "1607202240@1Vo_N0CD",
            1607202240,
            23,
            "cheinshin",
            "TVBS六都民調 侯奪冠、盧升第四、柯墊底",
            "新聞",
        )),
        of_sysop(summary(
            "M.1584665022.A.ED0",
            "1584665022@1UT16-xG",
            1644506386,
            17,
            "hellohiro",
            "為何打麻將叫賭博但買股票叫投資？",
            "問卦",
        )),
        and_then.clone(),
        ArticleSummary {
            editable: true,
            ..of_sysop(this_is_sysop())
        },
    ];
    let with_keyword = LoadGeneralArticlesParams {
        keyword: "然後".into(),
        max: 200,
        descending: true,
        ..Default::default()
    };
    for (params, list) in [
        (LoadGeneralArticlesParams::new(), everything.to_vec()),
        (with_keyword, vec![and_then]),
    ] {
        t.run_async("", async {
            let want = LoadGeneralArticlesResult {
                list: list.into_iter().map(Some).collect(),
                next_idx: String::new(),
                token_user: "SYSOP".into(),
            };
            assert_eq!(load(&params).await, Ok(want));
        });
    }
}

/// When SYSOP has read the board.
async fn board_read_at() -> Option<NanoTS> {
    let query = crate::bson_m! { "user_id" => "SYSOP".to_string(), "bid" => WHO_AM_I.to_string() };
    let collection = USER_BOARD_C.get();
    let found: Slice<UserReadBoard> = collection.find(&query, 0, None, None).await.unwrap();
    let read_at = found.first().map(|each| each.read_update_nano_ts);
    let everything = crate::bson_m! { "user_id" => "SYSOP".to_string() };
    collection.remove(&everything).await.unwrap();
    read_at
}

#[test]
fn the_board_is_read_by_whoever_gets_the_newest_articles() {
    let _state = setup_test();
    block_on(async {
        store_users_and_boards().await;
        store_posts("WhoAmI", WHO_AM_I, false).await;
        board_read_at().await;
        let params = |start_idx: &str, descending, max| LoadGeneralArticlesParams {
            start_idx: start_idx.into(),
            descending,
            max,
            ..Default::default()
        };
        let newest = "1608388506@1VtW-QXT";
        let oldest = "1234560000@19bUG021";
        for (params, is_read) in [
            (params("", true, 1), true),
            (params("", true, 200), true),
            (params(newest, true, 200), false),
            (params(oldest, true, 200), false),
            (params("", false, 6), false),
            (params("", false, 7), true),
            (params(newest, false, 1), true),
            (
                LoadGeneralArticlesParams {
                    keyword: "然後".into(),
                    ..params("", true, 200)
                },
                false,
            ),
        ] {
            let before = now_nano_ts();
            load(&params).await.unwrap();
            let read_at = board_read_at().await;
            assert_eq!(read_at.is_some(), is_read, "{params:?}");
            assert!(read_at.is_none_or(|read_at| read_at >= before));
        }
    });
}
