use super::articles_testinit::*;
use super::testinit::setup_test;
use super::*;
use crate::apitypes::Comment;
use crate::go_test;
use crate::testutil::block_on;
use crate::types::{DEFAULT_COLOR, Rune, Time8};

fn comment(cid: &str, the_type: u8, time: i64, owner: &str, utf8: &str, dbcs: Vec<u8>) -> Comment {
    let rune = Rune {
        utf8: utf8.into(),
        big5: dbcs.clone().into(),
        dbcs: dbcs.into(),
        color0: DEFAULT_COLOR,
        color1: DEFAULT_COLOR,
        ..Default::default()
    };
    Comment {
        fboard_id: "WhoAmI".into(),
        farticle_id: "M.1607937174.A.081".into(),
        comment_id: cid.into(),
        the_type: the_type.into(),
        create_time: Time8(time),
        sort_time: Time8(time),
        owner: owner.into(),
        content: vec![vec![Some(rune)].into()].into(),
        idx: format!("{time}000000000@{cid}"),
        ..Default::default()
    }
}

/// The text of a comment is filled with spaces.
fn padded(text: &[u8], n_spaces: usize) -> Vec<u8> {
    [text, &vec![b' '; n_spaces]].concat()
}

#[test]
fn test_load_article_comments() {
    let t = go_test!("TestLoadArticleComments");
    let _state = setup_test();
    let (user, c) = (login_user("SYSOP"), Context::default());
    block_on(async {
        store_users_and_boards().await;
        store_two_articles().await;
        let path = GetArticleDetailPath {
            fboard_id: "WhoAmI".into(),
            farticle_id: "M.1607937174.A.081".into(),
        };
        let params = GetArticleDetailParams {};
        get_article_detail(REMOTE_ADDR, &user, &params, &path, &c)
            .await
            .unwrap();
    });
    let boo = comment(
        "FlIk7pJMoAA:cLGi8fC4fapuiBkTXHU2OA",
        2,
        1608388624,
        "chhsiao123",
        "噓～",
        padded(b"\xbcN\xa1\xe3", 48),
    );
    let recommend = comment(
        "FlIk36uaIAA:FQaNH8WkdAbEGD7yp2Zkvg",
        1,
        1608388560,
        "chhsiao123",
        "推",
        padded(b"\xb1\xc0", 50),
    );
    let plain = comment(
        "FlIk0bNSyAA:3dK46zmOe5zmna12AC1gnQ",
        3,
        1608388500,
        "SYSOP",
        "推",
        padded(b"\xb1\xc0", 55),
    );
    let params = |start_idx: &str, descending, max| LoadArticleCommentsParams {
        start_idx: start_idx.into(),
        descending,
        max,
    };
    let path = LoadArticleCommentsPath {
        fboard_id: "WhoAmI".into(),
        farticle_id: "M.1607937174.A.081".into(),
    };
    for (params, list, next_idx) in [
        (
            LoadArticleCommentsParams::new(),
            vec![&boo, &recommend, &plain],
            "",
        ),
        (params("", true, 2), vec![&boo, &recommend], &*plain.idx),
        (params(&plain.idx, true, 2), vec![&plain], ""),
        (params("", false, 200), vec![&plain, &recommend, &boo], ""),
        (params("", false, 2), vec![&plain, &recommend], &*boo.idx),
        (params(&boo.idx, false, 2), vec![&boo], ""),
    ] {
        t.run_async("", async {
            let want = LoadArticleCommentsResult {
                list: list.into_iter().cloned().map(Some).collect(),
                next_idx: next_idx.into(),
                token_user: "SYSOP".into(),
            };
            let got = load_article_comments(REMOTE_ADDR, &user, &params, &path, &c).await;
            assert_eq!(got, Ok(want));
        });
    }
}
