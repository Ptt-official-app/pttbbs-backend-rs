use super::testinit::setup_test;
use super::user_board_perm_test::PERM_USER_ID;
use super::*;
use crate::go_test;
use crate::schema::ArticlePermInfo;

#[test]
fn test_check_user_article_perm_deletable_core() {
    let t = go_test!("TestCheckUserArticlePermDeletableCore");
    let _state = setup_test();
    let normal = UserBoardPermReadable::default();
    let sysop = UserBoardPermReadable {
        is_sysop: true,
        ..normal
    };
    let bm = UserBoardPermReadable {
        is_bm: true,
        ..normal
    };
    let police = UserBoardPermReadable {
        is_police: true,
        ..normal
    };
    let board_friend = UserBoardPermReadable {
        is_board_friend: true,
        ..normal
    };
    let user_id = PERM_USER_ID.into();
    for (name, owner, is_deleted, perm, expected) in [
        ("owner", PERM_USER_ID, false, &normal, Ok(())),
        (
            "deleted, even for the owner",
            PERM_USER_ID,
            true,
            &sysop,
            Err(ERR_NO_ARTICLE),
        ),
        ("BM", "other", false, &bm, Ok(())),
        ("sysop", "other", false, &sysop, Ok(())),
        (
            "police is not enough",
            "other",
            false,
            &police,
            Err(ERR_INVALID_USER),
        ),
        (
            "board friend is not enough",
            "other",
            false,
            &board_friend,
            Err(ERR_INVALID_USER),
        ),
    ] {
        t.run(name, || {
            let article_perm_info = ArticlePermInfo {
                bboard_id: "10_WhoAmI".into(),
                article_id: "1VrooM21SYSOP".into(),
                owner: owner.into(),
                is_deleted,
                ..Default::default()
            };
            let got = check_user_article_perm_deletable_core(&user_id, &article_perm_info, perm);
            assert_eq!(got, expected);

            // the batch version must agree with the single-article version.
            let article_id = article_perm_info.article_id.clone();
            let perm_map =
                check_user_articles_perm_deletable_core(&user_id, &[article_perm_info], perm);
            assert_eq!(perm_map, ArticlePermMap::from([(article_id, expected)]));
        });
    }
}

#[test]
fn test_check_user_articles_perm_editable_core() {
    let _t = go_test!("TestCheckUserArticlesPermEditableCore");
    let _state = setup_test();
    let article = |article_id: &str, owner: &str, is_deleted| ArticlePermInfo {
        article_id: article_id.into(),
        owner: owner.into(),
        is_deleted,
        ..Default::default()
    };
    let articles_perm_info = [
        article("owned", PERM_USER_ID, false),
        article("others", "other", false),
        article("deleted", PERM_USER_ID, true),
    ];

    // only the owner can edit: the function does not even take whether the user is BM or SYSOP.
    let got = check_user_articles_perm_editable_core(&PERM_USER_ID.into(), &articles_perm_info);

    let expected = ArticlePermMap::from([
        ("owned".into(), Ok(())),
        ("others".into(), Err(ERR_INVALID_USER)),
        ("deleted".into(), Err(ERR_NO_ARTICLE)),
    ]);
    assert_eq!(got, expected);
}
