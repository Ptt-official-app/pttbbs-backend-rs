use super::testinit::{deserialize_user_detail_and_update_db_for_test, setup_test};
use super::*;
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::{BBoardID, UUserID, Userec};
use crate::pttbbs::ptttype::{
    BN_ALLPOST_S, BRD_COOLDOWN, BRD_GUESTPOST, BRD_HIDE, BRD_POSTMASK, BRD_RESTRICTEDPOST,
    PERM_BASIC, PERM_BM, PERM_BOARD, PERM_LOGINOK, PERM_POLICE, PERM_POST, PERM_SYSOP,
    PERM_VIOLATELAW,
};
use crate::schema::{
    BoardPermInfo, BoardSummary, USER_C, USER_POSTTIME_B, USER_POSTTIME_UPDATE_NANO_TS_B,
    USER_USER_ID_B, UserBoard, UserPermInfo, get_user_perm_info, update_board_summaries,
};
use crate::testutil::block_on;
use crate::testutil::fixture::api_var;
use crate::types::{NanoTS, POSTTIME_REJECT, now_nano_ts};
use crate::{bson_m, go_test};

pub const PERM_USER_ID: &str = "testuser";
const PERM_BOARD_ID: &str = "10_WhoAmI";
const HOUR: i64 = 3_600_000_000_000;

fn perm_user() -> UserPermInfo {
    UserPermInfo {
        user_id: PERM_USER_ID.into(),
        userlevel: PERM_BASIC | PERM_POST | PERM_LOGINOK,
        over18: true,
        numlogindays: 100,
        ..Default::default()
    }
}

fn perm_board() -> BoardPermInfo {
    BoardPermInfo {
        bboard_id: PERM_BOARD_ID.into(),
        brdname: "WhoAmI".into(),
        ..Default::default()
    }
}

fn future_nano_ts() -> NanoTS {
    NanoTS(now_nano_ts().0 + HOUR)
}

fn past_nano_ts() -> NanoTS {
    NanoTS(now_nano_ts().0 - HOUR)
}

#[test]
fn test_check_user_board_perm_readable_core() {
    let t = go_test!("TestCheckUserBoardPermReadableCore");
    let _state = setup_test();

    struct Case {
        name: &'static str,
        user: fn(&mut UserPermInfo),
        board: fn(&mut BoardPermInfo),
        user_board: UserBoard,
        expected: Result<UserBoardPermReadable>,
    }
    let case = |name, expected| Case {
        name,
        user: |_| {},
        board: |_| {},
        user_board: UserBoard::default(),
        expected,
    };
    let normal = || Ok(UserBoardPermReadable::default());
    for tt in [
        case("normal user", normal()),
        Case {
            user: |u| u.userlevel |= PERM_SYSOP,
            board: |b| b.brd_attr = BRD_HIDE,
            ..case(
                "sysop reads a hidden board",
                Ok(UserBoardPermReadable {
                    is_sysop: true,
                    ..Default::default()
                }),
            )
        },
        Case {
            user: |u| u.userlevel |= PERM_POLICE,
            board: |b| b.level = PERM_BM,
            ..case(
                "police on a BM-level board",
                Ok(UserBoardPermReadable {
                    is_police: true,
                    ..Default::default()
                }),
            )
        },
        Case {
            user: |u| u.userlevel |= PERM_POLICE,
            ..case("police on a normal board is a normal user", normal())
        },
        Case {
            board: |b| {
                b.brd_attr = BRD_HIDE;
                b.bms = vec![PERM_USER_ID.into()].into();
            },
            ..case(
                "BM reads a hidden board",
                Ok(UserBoardPermReadable {
                    is_bm: true,
                    ..Default::default()
                }),
            )
        },
        Case {
            board: |b| b.brd_attr = BRD_HIDE,
            ..case(
                "hidden board, not a board friend",
                Err(ERR_PERM_BOARD_READ_HIDDEN),
            )
        },
        Case {
            board: |b| b.brd_attr = BRD_HIDE,
            user_board: UserBoard {
                board_friend: true,
                ..Default::default()
            },
            ..case("hidden board, board friend", normal())
        },
        Case {
            user_board: UserBoard {
                board_blocked: true,
                ..Default::default()
            },
            ..case("blocked by the user", Err(ERR_PERM_BOARD_READ_BLOCKED))
        },
        Case {
            user_board: UserBoard {
                board_reported: true,
                ..Default::default()
            },
            ..case("reported by the user", Err(ERR_PERM_BOARD_READ_REPORTED))
        },
        Case {
            user: |u| u.over18 = false,
            board: |b| b.is_over18 = true,
            ..case(
                "over-18 board, user not over 18",
                Err(ERR_PERM_BOARD_READ_NOT_OVER18),
            )
        },
        Case {
            board: |b| b.level = PERM_BOARD,
            ..case("board level not met", Err(ERR_PERM_BOARD_READ_PERMISSION))
        },
        Case {
            board: |b| {
                b.level = PERM_BOARD;
                b.brd_attr = BRD_POSTMASK;
            },
            ..case("board level only limits posting", normal())
        },
    ] {
        t.run_async(tt.name, async {
            let (mut user, mut board) = (perm_user(), perm_board());
            (tt.user)(&mut user);
            (tt.board)(&mut board);
            let user_id = PERM_USER_ID.into();
            let user_board = Some(&tt.user_board);
            let got =
                check_user_board_perm_readable_core(&user_id, &user, &board, user_board).await;
            assert_eq!(got, tt.expected);
        });
    }
}

enum Expected {
    Allowed,
    Error(crate::gocompat::error::Error),
    /// The error has the remaining cooldown time.
    ErrorWith(&'static str),
}

#[test]
fn test_check_user_board_perm_postable_core() {
    use Expected::{Allowed, Error, ErrorWith};

    let t = go_test!("TestCheckUserBoardPermPostableCore");
    let _state = setup_test();

    struct Case {
        name: &'static str,
        user: fn(&mut UserPermInfo),
        board: fn(&mut BoardPermInfo),
        user_board: UserBoard,
        is_sysop: bool,
        expected: Expected,
    }
    let case = |name, expected| Case {
        name,
        user: |_| {},
        board: |_| {},
        user_board: UserBoard::default(),
        is_sysop: false,
        expected,
    };
    let in_bucket_until = |board_bucket_expire_nano_ts| UserBoard {
        board_bucket_expire_nano_ts,
        ..Default::default()
    };
    for tt in [
        case("normal user", Allowed),
        Case {
            board: |b| b.brdname = BN_ALLPOST_S.into(),
            is_sysop: true,
            ..case(
                "read-only board, even for sysop",
                Error(ERR_PERM_POST_READ_ONLY),
            )
        },
        Case {
            user_board: in_bucket_until(future_nano_ts()),
            is_sysop: true,
            ..case("sysop ignores the bucket", Allowed)
        },
        Case {
            user_board: in_bucket_until(future_nano_ts()),
            ..case("in the bucket", Error(ERR_BOARD_BUCKET))
        },
        Case {
            user_board: in_bucket_until(past_nano_ts()),
            ..case("bucket expired", Allowed)
        },
        Case {
            user: |u| u.userlevel = PERM_BASIC,
            board: |b| b.brd_attr = BRD_GUESTPOST,
            ..case("guest-post board without post permission", Allowed)
        },
        Case {
            user: |u| u.userlevel = PERM_BASIC,
            ..case("no post permission", Error(ERR_PERM_BOARD_POST_POST))
        },
        Case {
            board: |b| b.brd_attr = BRD_RESTRICTEDPOST,
            ..case(
                "restricted post, not a board friend",
                Error(ERR_PERM_BOARD_POST_RESTRICTED),
            )
        },
        Case {
            board: |b| b.brd_attr = BRD_RESTRICTEDPOST,
            user_board: UserBoard {
                board_friend: true,
                ..Default::default()
            },
            ..case("restricted post, board friend", Allowed)
        },
        Case {
            user: |u| u.userlevel |= PERM_VIOLATELAW,
            ..case(
                "violate law on a normal board",
                Error(ERR_PERM_BOARD_POST_VIOLATE_LAW),
            )
        },
        Case {
            user: |u| u.userlevel |= PERM_VIOLATELAW,
            board: |b| b.level = PERM_VIOLATELAW,
            ..case("violate law on a board for violators", Allowed)
        },
        Case {
            board: |b| b.level = PERM_BOARD,
            ..case("board level not met", Error(ERR_PERM_BOARD_POST_PERMISSION))
        },
        Case {
            user: |u| u.numlogindays = 19,
            board: |b| b.post_limit_logins = 2,
            ..case(
                "not enough login days",
                Error(ERR_PERM_BOARD_POST_LOGIN_DAYS),
            )
        },
        Case {
            user: |u| u.numlogindays = 20,
            board: |b| b.post_limit_logins = 2,
            ..case("just enough login days", Allowed)
        },
        Case {
            user: |u| u.bad_post = 6,
            board: |b| b.post_limit_badpost = 250,
            ..case("too many bad posts", Error(ERR_PERM_BOARD_POST_POST_LIMIT))
        },
        Case {
            user: |u| u.bad_post = 5,
            board: |b| b.post_limit_badpost = 250,
            ..case("bad posts within the limit", Allowed)
        },
        Case {
            user: |u| {
                u.cooldown_nano_ts = past_nano_ts();
                u.posttime = POSTTIME_REJECT;
            },
            board: |b| b.brd_attr = BRD_COOLDOWN,
            ..case("cooldown expired", Allowed)
        },
        Case {
            user: |u| {
                u.userlevel |= PERM_SYSOP;
                u.cooldown_nano_ts = future_nano_ts();
            },
            board: |b| b.brd_attr = BRD_COOLDOWN,
            ..case("sysop level ignores cooldown", Allowed)
        },
        Case {
            user: |u| u.cooldown_nano_ts = future_nano_ts(),
            board: |b| b.brd_attr = BRD_COOLDOWN,
            ..case("cooldown board", ErrorWith("board cooldown "))
        },
        Case {
            user: |u| {
                u.cooldown_nano_ts = future_nano_ts();
                u.posttime = POSTTIME_REJECT;
            },
            ..case("posttime rejected", ErrorWith("board posttime "))
        },
        Case {
            user: |u| {
                u.cooldown_nano_ts = future_nano_ts();
                u.posttime = 1;
            },
            board: |b| b.n_user = 4000,
            ..case("flood on a popular board", ErrorWith("flood reject "))
        },
        Case {
            user: |u| {
                u.cooldown_nano_ts = future_nano_ts();
                u.posttime = 9;
            },
            ..case("posttime below the limit of a quiet board", Allowed)
        },
        Case {
            user: |u| {
                u.cooldown_nano_ts = future_nano_ts();
                u.posttime = 10;
            },
            ..case("flood on a quiet board", ErrorWith("flood reject "))
        },
    ] {
        t.run_async(tt.name, async {
            let (mut user, mut board) = (perm_user(), perm_board());
            (tt.user)(&mut user);
            (tt.board)(&mut board);
            let readable = UserBoardPermReadable {
                is_sysop: tt.is_sysop,
                ..Default::default()
            };
            let (user_id, board_id) = (PERM_USER_ID.into(), PERM_BOARD_ID.into());
            let got = check_user_board_perm_postable_core(
                &user_id,
                &board_id,
                &user,
                &board,
                Some(&tt.user_board),
                &readable,
            );
            let got = got.await;
            match tt.expected {
                Allowed => assert_eq!(got, Ok(())),
                Error(error) => assert_eq!(got, Err(error)),
                ErrorWith(text) => assert!(got.unwrap_err().to_string().contains(text)),
            }
        });
    }
}

#[test]
fn test_check_user_board_perm_creatable_core() {
    let t = go_test!("TestCheckUserBoardPermCreatableCore");
    let _state = setup_test();
    let refused = Err(ERR_PERM_BOARD_CREATE_PERMISSION);
    for (name, userlevel, expected) in [
        ("sysop", PERM_SYSOP, Ok(())),
        ("board admin", PERM_BOARD, Ok(())),
        ("normal user", PERM_BASIC | PERM_POST, refused),
    ] {
        t.run(name, || {
            let user_perm_info = UserPermInfo {
                userlevel,
                ..Default::default()
            };
            let got = check_user_board_perm_creatable_core(&user_perm_info);
            assert_eq!(got, expected);
        });
    }
}

#[test]
fn test_check_board_bm() {
    let t = go_test!("TestCheckBoardBM");
    let _state = setup_test();
    let class_id: BBoardID = "2_Class".into();
    let class = BoardSummary {
        bboard_id: class_id.clone(),
        brdname: "Class".into(),
        bms: vec!["classBM".into()].into(),
        ..Default::default()
    };
    block_on(update_board_summaries(&[class], now_nano_ts())).unwrap();

    let board_bm: Slice<UUserID> = vec!["boardBM".into()].into();
    for (name, user_id, bms, parent_id, expected) in [
        ("BM of the board", "boardBM", &board_bm, "2_Class", true),
        (
            "BM of the parent class",
            "classBM",
            &board_bm,
            "2_Class",
            true,
        ),
        ("not a BM", PERM_USER_ID, &board_bm, "2_Class", false),
        (
            "parent not in db",
            PERM_USER_ID,
            &Slice::default(),
            "3_NotExists",
            false,
        ),
    ] {
        t.run_async(name, async {
            let got = check_board_bm(&user_id.into(), bms, &parent_id.into()).await;
            assert_eq!(got, Ok(expected));
        });
    }
}

#[test]
fn test_check_cooldown_expired_cooldown_resets_posttime() {
    let _t = go_test!("Test_checkCooldown_expiredCooldownResetsPosttime");
    let _state = setup_test();
    let user_id: UUserID = "chhsiao123".into();
    let posttime = async || {
        get_user_perm_info(&user_id)
            .await
            .unwrap()
            .unwrap()
            .posttime
    };
    let user_b: Option<Userec> = api_var("testUserChhsiao123_b");
    let ts = NanoTS(123456891000000000);
    block_on(async {
        deserialize_user_detail_and_update_db_for_test(&user_b.unwrap(), ts).await;
        // write directly: the test user has no posttime_update_nano_ts, so the update_user_posttime
        // filter never matches.
        let filter = bson_m! { USER_USER_ID_B => user_id };
        let update = bson_m! { USER_POSTTIME_B => 3, USER_POSTTIME_UPDATE_NANO_TS_B => 0 };
        USER_C
            .get()
            .update_one_only(&filter, &update)
            .await
            .unwrap();
        assert_eq!(posttime().await, 3);

        let user_perm_info = UserPermInfo {
            userlevel: PERM_POST,
            cooldown_nano_ts: NanoTS(now_nano_ts().0 - 1),
            posttime: 3,
            ..Default::default()
        };
        let board_perm_info = BoardPermInfo {
            n_user: 4000,
            ..Default::default()
        };
        check_cooldown(&user_id, &user_perm_info, &board_perm_info)
            .await
            .unwrap();
        assert_eq!(posttime().await, 0);
    });
}
