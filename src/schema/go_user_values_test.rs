//! The values here are the same as in `tools/schema/user_values_test.go`.

use super::*;
use crate::bson_m;
use crate::gocompat::Slice;
use crate::pttbbs::bbs::UUserID;
use crate::pttbbs::ptt::fav::{FavT, Favh};
use crate::pttbbs::ptttype::{Bid, BrdAttr, ChessCode, PERM, PERM2, PagerMode, UFlag};
use crate::types::NanoTS;

const TEXT: &str = "<測試> & \"\\\u{2028}";
const NOW: i64 = 1234567890123456789;

fn after(nanoseconds: i64) -> NanoTS {
    NanoTS(NOW + nanoseconds)
}

fn board() -> Board {
    Board {
        version: 1,
        bboard_id: "1_whole".into(),
        brdname: "Brdname 測試".into(),
        title: TEXT.into(),
        brd_attr: BrdAttr((1 << 31) | 5),
        board_type: "BoardType 測試".into(),
        category: "Category 測試".into(),
        n_user: 8,
        bms: vec!["SYSOP".into(), "test".into()].into(),
        total: 1 << 40,
        last_post_time: after(11),
        update_time: after(12),
        vote_limit_logins: 13,
        post_limit_logins: 14,
        vote_limit_badpost: -15,
        post_limit_badpost: 16,
        parent_id: "1_board".into(),
        n_vote: -18,
        vote_closing_time: after(19),
        level: PERM((1 << 31) | 5),
        last_set_time: after(21),
        post_expire: Bid(-1 << 31),
        post_type: vec!["a".to_string(), TEXT.to_string()].into(),
        post_template: vec![true, false].into(),
        end_gamble_nano_ts: after(25),
        fast_recommend_pause: after(26),
        is_deleted: true,
        update_nano_ts: after(28),
        gid: Bid(-1 << 31),
        bid: Bid(-1 << 31),
        idx_by_name: "IdxByName 測試".into(),
        idx_by_class: "IdxByClass 測試".into(),
        chess_country: ChessCode(7),
        is_popular: true,
        is_over18: true,
        is_over18_update_nano_ts: after(36),
        is_no_stats: true,
        is_group_board: true,
        is_hide: true,
        is_post_mask: true,
        is_anonymous: true,
        is_default_anonymous: true,
        is_no_credit: true,
        is_vote_board: true,
        is_warn_eol: true,
        is_no_comment: true,
        is_angel_anonymous: true,
        is_sym_link: true,
        is_no_boo: true,
        is_board_member_only_post: true,
        is_guest_post: true,
        is_cooldown: true,
        is_ip_log_comment: true,
        is_no_reply: true,
        is_aligned_comment: true,
        is_no_self_del_post: true,
        is_bm_mask_content: true,
        lemmy_id: 58,
        lemmy_update_ns: after(59),
    }
}

fn board_summary() -> BoardSummary {
    BoardSummary {
        bboard_id: "2_summary".into(),
        brdname: "summary".into(),
        title: TEXT.into(),
        brd_attr: BrdAttr((1 << 31) | 5),
        board_type: "BoardType 測試".into(),
        category: "Category 測試".into(),
        n_user: 7,
        bms: vec![].into(),
        total: 1 << 40,
        last_post_time: after(10),
        update_nano_ts: after(12),
        parent_id: "1_board".into(),
        gid: Bid(-1 << 31),
        bid: Bid(2),
        idx_by_name: "IdxByName 測試".into(),
        idx_by_class: "IdxByClass 測試".into(),
        is_popular: true,
        is_over18: true,
        is_over18_update_nano_ts: after(20),
        is_no_stats: true,
        is_group_board: true,
        is_hide: true,
        is_post_mask: true,
        is_anonymous: true,
        is_default_anonymous: true,
        is_no_credit: true,
        is_vote_board: true,
        is_warn_eol: true,
        is_no_comment: true,
        is_angel_anonymous: true,
        is_sym_link: true,
        is_no_boo: true,
        is_board_member_only_post: true,
        is_guest_post: true,
        is_cooldown: true,
        is_ip_log_comment: true,
        is_no_reply: true,
        is_aligned_comment: true,
        is_no_self_del_post: true,
        is_bm_mask_content: true,
        lemmy_id: -42,
        lemmy_update_ns: after(43),
        ..Default::default()
    }
}

fn board_detail() -> BoardDetail {
    BoardDetail {
        bboard_id: "3_detail".into(),
        brdname: "detail".into(),
        title: TEXT.into(),
        brd_attr: BrdAttr((1 << 31) | 5),
        board_type: "BoardType 測試".into(),
        category: "Category 測試".into(),
        n_user: 7,
        total: 1 << 40,
        last_post_time: after(10),
        update_time: after(11),
        vote_limit_logins: -12,
        post_limit_logins: 13,
        vote_limit_badpost: 14,
        post_limit_badpost: -15,
        parent_id: "1_board".into(),
        n_vote: 17,
        vote_closing_time: after(18),
        level: PERM((1 << 31) | 5),
        last_set_time: after(20),
        post_expire: Bid(-1 << 31),
        post_type: vec!["a".to_string(), TEXT.to_string()].into(),
        post_template: vec![].into(),
        end_gamble_nano_ts: after(24),
        fast_recommend_pause: after(25),
        update_nano_ts: after(27),
        gid: Bid(-1 << 31),
        bid: Bid(3),
        idx_by_name: "IdxByName 測試".into(),
        idx_by_class: "IdxByClass 測試".into(),
        chess_country: ChessCode(7),
        ..Default::default()
    }
}

fn board_banuser() -> BoardBanUser {
    BoardBanUser {
        board_id: "1_board".into(),
        user_id: "UserID".into(),
        end_nano_ts: after(3),
        poster_id: "PosterID".into(),
        reason: "Reason 測試".into(),
        update_nano_ts: after(6),
    }
}

fn board_friend() -> BoardFriend {
    BoardFriend {
        board_id: "1_board".into(),
        user_id: "UserID".into(),
        update_nano_ts: after(3),
    }
}

fn user() -> User {
    User {
        version: 1,
        user_id: "whole".into(),
        username: "Username 測試".into(),
        username_ns: after(4),
        family_name: "FamilyName 測試".into(),
        given_name: "GivenName 測試".into(),
        locale: "Locale 測試".into(),
        realname: TEXT.into(),
        nickname: "Nickname 測試".into(),
        is_government_id: true,
        is_government_id_ns: after(11),
        uflag: UFlag((1 << 31) | 5),
        userlevel: PERM((1 << 31) | 5),
        numlogindays: 14,
        numposts: -15,
        firstlogin: after(16),
        lastlogin: after(17),
        last_ip: "LastIP 測試".into(),
        last_host: "LastHost 測試".into(),
        money: 1 << 40,
        ptt_email: "PttEmail 測試".into(),
        justify: "Justify 測試".into(),
        over18: true,
        pager_ui_type: 224,
        pager: PagerMode(3),
        invisible: true,
        exmailbox: (1 << 31) + 27,
        career: "Career 測試".into(),
        role: (1 << 31) + 29,
        last_seen: after(30),
        time_set_angel: after(31),
        time_play_angel: after(32),
        last_song: after(33),
        login_view: (1 << 31) + 34,
        vlcount: 35,
        five_win: -36,
        five_lose: 37,
        five_tie: 38,
        chc_win: -39,
        chc_lose: 40,
        chc_tie: 41,
        conn6_win: -42,
        conn6_lose: 43,
        conn6_tie: 44,
        go_win: -45,
        go_lose: 46,
        go_tie: 47,
        dark_win: -48,
        dark_lose: 49,
        dark_tie: 50,
        ua_version: 201,
        signature: 202,
        bad_post: 53,
        my_angel: "MyAngel".into(),
        chess_elo_rating: 55,
        time_remove_bad_post: after(56),
        time_violate_law: after(57),
        is_deleted: true,
        update_nano_ts: after(59),
        user_level2: PERM2((1 << 31) | 5),
        update_nano_ts2: after(61),
        avatar: b"\xb4\xfa\x00".to_vec().into(),
        avatar_nano_ts: after(63),
        cooldown_nano_ts: after(64),
        cooldown_update_nano_ts: after(65),
        posttime: -66,
        posttime_update_nano_ts: after(67),
    }
}

fn user_detail() -> UserDetail {
    UserDetail {
        user_id: "detail".into(),
        username: "detail".into(),
        realname: TEXT.into(),
        nickname: "Nickname 測試".into(),
        is_government_id: true,
        uflag: UFlag((1 << 31) | 5),
        userlevel: PERM((1 << 31) | 5),
        numlogindays: 8,
        numposts: -9,
        firstlogin: after(10),
        lastlogin: after(11),
        last_ip: "LastIP 測試".into(),
        last_host: "LastHost 測試".into(),
        money: 1 << 40,
        ptt_email: "a+<b>@example.com".into(),
        justify: "Justify 測試".into(),
        over18: true,
        pager_ui_type: 218,
        pager: PagerMode(3),
        invisible: true,
        exmailbox: (1 << 31) + 21,
        career: "Career 測試".into(),
        role: (1 << 31) + 23,
        last_seen: after(24),
        time_set_angel: after(25),
        time_play_angel: after(26),
        last_song: after(27),
        login_view: (1 << 31) + 28,
        vlcount: 29,
        five_win: -30,
        five_lose: 31,
        five_tie: 32,
        chc_win: -33,
        chc_lose: 34,
        chc_tie: 35,
        conn6_win: -36,
        conn6_lose: 37,
        conn6_tie: 38,
        go_win: -39,
        go_lose: 40,
        go_tie: 41,
        dark_win: -42,
        dark_lose: 43,
        dark_tie: 44,
        ua_version: 245,
        signature: 246,
        bad_post: 47,
        my_angel: "MyAngel".into(),
        chess_elo_rating: 49,
        time_remove_bad_post: after(50),
        time_violate_law: after(51),
        update_nano_ts: after(53),
        user_level2: PERM2((1 << 31) | 5),
        update_nano_ts2: after(55),
        ..Default::default()
    }
}

fn user_aloha() -> UserAloha {
    UserAloha {
        user_id: "UserID".into(),
        aloha_id: "AlohaID".into(),
        update_nano_ts: after(3),
    }
}

fn user_friend() -> UserFriend {
    UserFriend {
        user_id: "UserID".into(),
        friend_id: "FriendID".into(),
        update_nano_ts: after(3),
    }
}

fn user_reject() -> UserReject {
    UserReject {
        uuser_id: "UUserID".into(),
        reject_id: "RejectID".into(),
        update_nano_ts: after(3),
    }
}

fn user_board() -> UserBoard {
    UserBoard {
        user_id: "UserID".into(),
        bboard_id: "1_board".into(),
        read_update_nano_ts: after(3),
        board_friend: true,
        board_friend_update_nano_ts: after(5),
        board_bucket_expire_nano_ts: after(6),
        board_bucket_reason: "BoardBucketReason 測試".into(),
        board_bucket_update_nano_ts: after(8),
        board_blocked: true,
        board_blocked_reason: "BoardBlockedReason 測試".into(),
        board_blocked_update_nano_ts: after(11),
        board_reported: true,
        board_reported_reason: "BoardReportedReason 測試".into(),
        board_reported_update_nano_ts: after(14),
    }
}

fn user_read_board() -> UserReadBoard {
    UserReadBoard {
        user_id: "SYSOP".into(),
        bboard_id: "1_board".into(),
        read_update_nano_ts: after(3),
    }
}

fn user_read_article() -> UserReadArticle {
    UserReadArticle {
        user_id: "reader".into(),
        board_id: "1_board".into(),
        article_id: "article".into(),
        board_article_id: "1_board:article".into(),
        read_update_nano_ts: after(5),
    }
}

fn user_folder() -> UserFavorites {
    UserFavorites {
        user_id: "SYSOP".into(),
        double_buffer_idx: 1,
        fav_idx: 1,
        level_idx: ":1:2".into(),
        idx: 5,
        update_nano_ts: after(6),
        mtime: after(7),
        the_type: FavT(2),
        attr: Favh(9),
        the_id: 10,
        folder_title: TEXT.into(),
        folder_meta: Some(FolderMeta {
            fav_num: 1,
            n_boards: 2,
            n_lines: -3,
            n_folders: 4,
        }),
    }
}

fn user_favorite() -> UserFavorites {
    UserFavorites {
        user_id: "SYSOP".into(),
        double_buffer_idx: 1,
        fav_idx: 2,
        level_idx: ":1:2".into(),
        idx: 5,
        update_nano_ts: after(6),
        mtime: after(7),
        the_type: FavT(2),
        attr: Favh(9),
        the_id: 10,
        folder_title: "".into(),
        ..Default::default()
    }
}

fn user_favorites_meta() -> UserFavoritesMeta {
    UserFavoritesMeta {
        user_id: "SYSOP".into(),
        double_buffer_idx: 2,
        update_nano_ts: after(3),
        mtime: after(4),
        folder_meta: FolderMeta {
            fav_num: 1,
            n_boards: 2,
            n_lines: -3,
            n_folders: 4,
        },
    }
}

fn user_visit() -> UserVisit {
    UserVisit {
        user_id: "SYSOP".into(),
        action: "Action 測試".into(),
        update_nano_ts: after(3),
    }
}

fn user_email() -> UserEmail {
    UserEmail {
        user_id: "SYSOP".into(),
        email: "a+<b>@example.com".into(),
        is_default: true,
        create_nano_ts: after(0),
        update_nano_ts: after(1),
    }
}

fn user_id_email() -> UserIDEmail {
    UserIDEmail {
        user_id: "SYSOP".into(),
        id_email: "a+<b>@example.com".into(),
        is_set: true,
        update_nano_ts: after(1),
    }
}

fn sysop() -> UUserID {
    "SYSOP".into()
}

/// `createRustValues`
async fn create_values() {
    macro_rules! create {
        ($slot:ident, $field:literal => $id:literal, $value:expr) => {
            let query = bson_m! { $field => $id.to_string() };
            $slot.get().create_only(&query, &$value).await.unwrap();
        };
    }
    create!(BOARD_C, "bid" => "1_whole", board());
    create!(BOARD_BANUSER_C, "user_id" => "UserID", board_banuser());
    create!(BOARD_FRIEND_C, "user_id" => "UserID", board_friend());
    create!(USER_C, "user_id" => "whole", user());
    create!(USER_ALOHA_C, "user_id" => "UserID", user_aloha());
    create!(USER_FRIEND_C, "user_id" => "UserID", user_friend());
    create!(USER_REJECT_C, "user_id" => "UUserID", user_reject());
    create!(USER_BOARD_C, "user_id" => "UserID", user_board());
}

/// `writeRustUsers`
pub(super) async fn write_users() {
    let now = after(0);
    create_values().await;
    update_board_summaries(&[board_summary()], now)
        .await
        .unwrap();
    update_board_details(&[board_detail()], now).await.unwrap();
    update_user_detail(&user_detail()).await.unwrap();
    let named = "named".into();
    create_username(&named, TEXT, now).await.unwrap();
    update_user_is_government_id(&named, true, after(1))
        .await
        .unwrap();
    set_user_is_government_id_over18(&named, after(2))
        .await
        .unwrap();

    update_user_read_boards(&[user_read_board()], now)
        .await
        .unwrap();
    update_user_read_article(&mut user_read_article())
        .await
        .unwrap();

    let email = "a+<b>@example.com";
    for (user_id, email, is_default) in [
        (sysop(), email, false),
        ("test".into(), "default@example.com", true),
    ] {
        create_user_email(&user_id, email, is_default, now)
            .await
            .unwrap();
        update_user_email_is_default(&user_id, email, !is_default, after(1))
            .await
            .unwrap();
    }
    create_user_id_email(&sysop(), email, now).await.unwrap();
    update_user_id_email_is_set(&sysop(), email, true, after(1))
        .await
        .unwrap();
    create_user_id_email(&"test".into(), "not-set@example.com", now)
        .await
        .unwrap();

    let favorites = [user_folder(), user_favorite()];
    update_user_favorites(&sysop(), 1, &favorites, now, now)
        .await
        .unwrap();
    update_user_favorites_meta(&user_favorites_meta())
        .await
        .unwrap();
    update_user_visit(&user_visit()).await.unwrap();
    set_user_visit_count(i64::MIN).await.unwrap();
}

/// `readRustUsers`
pub(super) async fn read_users() {
    macro_rules! assert_document {
        ($slot:ident, $field:literal => $id:literal, $value:expr) => {
            let query = bson_m! { $field => $id.to_string() };
            assert_eq!($slot.get().find_one(&query, None).await, Ok($value));
        };
    }
    assert_document!(BOARD_C, "bid" => "1_whole", board());
    assert_document!(BOARD_BANUSER_C, "user_id" => "UserID", board_banuser());
    assert_document!(BOARD_FRIEND_C, "user_id" => "UserID", board_friend());
    assert_document!(USER_C, "user_id" => "whole", user());
    assert_document!(USER_ALOHA_C, "user_id" => "UserID", user_aloha());
    assert_document!(USER_FRIEND_C, "user_id" => "UserID", user_friend());
    assert_document!(USER_REJECT_C, "user_id" => "UUserID", user_reject());
    assert_document!(USER_BOARD_C, "user_id" => "UserID", user_board());
    assert_document!(USER_VISIT_C, "user_id" => "SYSOP", user_visit());

    let got = get_board_summary(&"2_summary".into()).await;
    assert_eq!(got, Ok(Some(board_summary())));
    let got = get_board_detail(&"3_detail".into(), None).await;
    assert_eq!(got, Ok(Some(board_detail())));
    let got = get_user_detail_by_user_id(&"detail".into()).await;
    assert_eq!(got, Ok(user_detail()));
    let named = User {
        user_id: "named".into(),
        username: TEXT.into(),
        username_ns: after(0),
        is_government_id: true,
        is_government_id_ns: after(2),
        over18: true,
        ..Default::default()
    };
    assert_document!(USER_C, "user_id" => "named", named);

    let got = find_user_read_boards(&sysop(), &vec!["1_board".into()].into()).await;
    assert_eq!(got, Ok(vec![user_read_board()].into()));
    let ids: Slice<_> = vec!["1_board:article".into()].into();
    let got = find_user_read_articles_by_board_article_ids(&"reader".into(), &ids).await;
    assert_eq!(got, Ok(vec![user_read_article()].into()));

    let got = get_user_email_by_email("a+<b>@example.com").await;
    assert_eq!(got, Ok(Some(user_email())));
    let got = get_user_email_by_email("default@example.com").await;
    assert!(!got.unwrap().unwrap().is_default);
    let got = get_user_id_email_by_user_id(&sysop(), after(0)).await;
    assert_eq!(got, Ok(Some(user_id_email())));
    let got = get_user_id_email_by_email("not-set@example.com", after(0)).await;
    let not_set = UserIDEmail {
        user_id: "test".into(),
        id_email: "not-set@example.com".into(),
        update_nano_ts: after(0),
        ..Default::default()
    };
    assert_eq!(got, Ok(Some(not_set)));

    let got = get_all_user_favorites(&sysop(), 1, user_folder().mtime).await;
    assert_eq!(got, Ok(vec![user_folder(), user_favorite()].into()));
    let got = get_user_favorites_meta(&sysop()).await;
    assert_eq!(got, Ok(Some(user_favorites_meta())));
    assert_eq!(get_user_visit_count().await, i64::MIN);
}
