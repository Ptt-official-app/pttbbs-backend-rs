//! The values here are the same as in `tools/schema/article_values_test.go`.

use super::*;
use crate::bson_m;
use crate::gocompat::{Bytes, Slice};
use crate::pttbbs::bbs::{ArticleID, BBoardID};
use crate::pttbbs::ptttype::{
    COMMENT_TYPE_REPLY, FILE_MARKED, FileMode, SUBJECT_DELETED, SUBJECT_FORWARD,
};
use crate::types::{
    COLOR_BACKGROUND_WHITE, COLOR_FOREGROUND_BLACK, Color, DEFAULT_COLOR, ManArticleID, NanoTS,
    Rune,
};

const TEXT: &str = "<測試> & \"\\\u{2028}";
const NOW: i64 = 1234567890123456789;

fn after(nanoseconds: i64) -> NanoTS {
    NanoTS(NOW + nanoseconds)
}

fn board() -> BBoardID {
    "1_board".into()
}

fn content() -> Slice<Slice<Option<Rune>>> {
    let color = Color {
        foreground: COLOR_FOREGROUND_BLACK,
        background: COLOR_BACKGROUND_WHITE,
        highlight: true,
        ..Default::default()
    };
    let full = Rune {
        utf8: TEXT.into(),
        big5: b"\xb4\xfa".to_vec().into(),
        dbcs: Bytes::from(vec![]),
        dbcs_str: "dbcs".into(),
        color0: color,
        color1: DEFAULT_COLOR,
    };
    let lines = [
        vec![Some(full), Some(Rune::default())].into(),
        vec![].into(),
        Slice::nil(),
    ];
    lines.into_iter().collect()
}

fn article() -> Article {
    Article {
        version: 1,
        bboard_id: board(),
        article_id: "whole".into(),
        board_article_id: "1_board:whole".into(),
        is_deleted: true,
        filename: "M.1234567890.A.ABC".into(),
        create_time: after(0),
        mtime: after(1),
        recommend: -100,
        owner: "SYSOP".into(),
        full_title: format!("Re: [測試] {TEXT}"),
        title: TEXT.into(),
        money: 1 << 40,
        class: "測試".into(),
        filemode: FileMode(255),
        title_regex: vec!["測".to_string(), "試".to_string()].into(),
        idx: "1234567890@whole".into(),
        update_nano_ts: after(2),
        content_mtime: after(3),
        content_md5: "md5".into(),
        content_id: "content".into(),
        content: content(),
        content_prefix: content()[..1].to_vec().into(),
        ip: "127.0.0.1".into(),
        host: "臺灣".into(),
        bbs: "批踢踢實業坊".into(),
        content_update_nano_ts: after(4),
        signature_dbcs: b"--\n\xb4\xfa".to_vec().into(),
        signature_md5: "signature".into(),
        first_comments_md5: "first".into(),
        first_comments_last_time: after(5),
        first_comments_update_nano_ts: after(6),
        n_comments: 7,
        comments_update_nano_ts: after(8),
        rank: -9,
        rank_to_update_nano_ts: after(10),
        rank_update_nano_ts: after(11),
        subject_type: SUBJECT_DELETED,
        is_bottom: true,
    }
}

fn article_summary(article_id: &str) -> ArticleSummaryWithRegex {
    ArticleSummaryWithRegex {
        bboard_id: board(),
        article_id: article_id.into(),
        board_article_id: format!("1_board:{article_id}").as_str().into(),
        is_deleted: false,
        create_time: after(0),
        mtime: after(1),
        recommend: 3,
        owner: "SYSOP".into(),
        full_title: "Fw: [閒聊] ab".into(),
        title: "ab".into(),
        money: 4,
        class: "閒聊".into(),
        filemode: FILE_MARKED,
        title_regex: ["a", "b", "ab"].map(String::from).into_iter().collect(),
        idx: format!("1234567890@{article_id}"),
        update_nano_ts: after(0),
        n_comments: 5,
        rank: 6,
        subject_type: SUBJECT_FORWARD,
        is_bottom: true,
    }
}

fn content_info() -> ArticleContentInfo {
    ArticleContentInfo {
        content_md5: "md5".into(),
        content: content(),
        content_prefix: vec![].into(),
        ip: "127.0.0.1".into(),
        host: "臺灣".into(),
        bbs: "批踢踢實業坊".into(),
        content_update_nano_ts: after(0),
        signature_dbcs: vec![].into(),
        signature_md5: "signature".into(),
        ..Default::default()
    }
}

fn comments() -> [Comment; 3] {
    let full = Comment {
        bboard_id: board(),
        article_id: "whole".into(),
        comment_id: "full".into(),
        the_type: COMMENT_TYPE_REPLY,
        ref_ids: vec!["other".into()].into(),
        create_time: after(0),
        owner: "SYSOP".into(),
        content: content(),
        ip: "127.0.0.1".into(),
        host: "臺灣".into(),
        md5: "md5".into(),
        first_create_time: after(1),
        inferred_create_time: after(2),
        new_create_time: after(3),
        sort_time: after(4),
        the_date: "02/29 12:34".into(),
        dbcs: b"\xb1\xc0".to_vec().into(),
        dbcs_str: "推".into(),
        edit_nano_ts: after(5),
        update_nano_ts: after(0),
        ..Default::default()
    };
    let empty = Comment {
        bboard_id: board(),
        article_id: "whole".into(),
        comment_id: "empty".into(),
        ref_ids: vec![].into(),
        ..Default::default()
    };
    let removed = Comment {
        bboard_id: board(),
        article_id: "whole".into(),
        comment_id: "removed".into(),
        delete_reason: "reason".into(),
        ..Default::default()
    };
    [full, empty, removed]
}

fn content_blocks() -> Slice<ContentBlock> {
    let block = |idx| ContentBlock {
        bboard_id: board(),
        article_id: "whole".into(),
        content_id: "content".into(),
        idx,
        ..Default::default()
    };
    let full = ContentBlock {
        content: content(),
        update_nano_ts: after(0),
        ..block(0)
    };
    vec![full, block(1)].into()
}

fn man_article() -> ManArticle {
    ManArticle {
        version: 1,
        bboard_id: board(),
        article_id: "D1/M.1234567890.A.ABC".into(),
        level_idx: "D1".into(),
        is_deleted: true,
        create_time: after(0),
        mtime: after(1),
        title: TEXT.into(),
        filemode: FileMode(255),
        is_dir: true,
        update_nano_ts: after(2),
        content_mtime: after(3),
        content_md5: "md5".into(),
        content_id: "content".into(),
        content: content(),
        content_update_nano_ts: after(4),
        idx: 5,
    }
}

fn man_article_query() -> ManArticleQuery {
    ManArticleQuery {
        bboard_id: board(),
        level_idx: "D1".into(),
        idx: 5,
    }
}

fn man_article_summary() -> ManArticleSummary {
    ManArticleSummary {
        bboard_id: board(),
        article_id: "D2".into(),
        level_idx: "".into(),
        create_time: after(0),
        mtime: after(1),
        title: TEXT.into(),
        is_dir: true,
        update_nano_ts: after(0),
        idx: 1,
    }
}

fn man_content_info() -> ManArticleContentInfo {
    ManArticleContentInfo {
        content_md5: "md5".into(),
        content: content(),
        content_update_nano_ts: after(0),
        ..Default::default()
    }
}

fn user_article() -> UserArticle {
    UserArticle {
        user_id: "SYSOP".into(),
        board_id: board(),
        article_id: "whole".into(),
        board_article_id: "1_board:whole".into(),
        read_update_nano_ts: after(0),
        article_blocked: true,
        article_blocked_reason: TEXT.into(),
        article_blocked_update_nano_ts: after(1),
        article_reported: true,
        article_reported_reason: TEXT.into(),
        article_reported_update_nano_ts: after(2),
    }
}

/// `writeRustArticles`
pub(super) async fn write_articles() {
    let (board, now) = (&board(), after(0));
    let whole: &ArticleID = &"whole".into();
    let content_id: &ArticleID = &"content".into();

    let query = article_query(board, whole);
    let article_c = ARTICLE_C.get();
    article_c.create_only(&query, &article()).await.unwrap();
    let summaries = ["summary", "deleted"].map(article_summary);
    update_article_summary_with_regexes(&summaries, now)
        .await
        .unwrap();
    delete_articles(board, &vec!["deleted".into()].into(), after(1))
        .await
        .unwrap();
    update_article_content_info(board, content_id, &content_info())
        .await
        .unwrap();
    update_article_content_mtime(board, content_id, now)
        .await
        .unwrap();
    update_article_first_comments(&ArticleFirstComments {
        bboard_id: board.clone(),
        article_id: content_id.clone(),
        first_comments_md5: "first".into(),
        first_comments_last_time: now,
        first_comments_update_nano_ts: after(1),
        ..Default::default()
    })
    .await
    .unwrap();
    assert_eq!(
        update_article_rank(board, content_id, -2, now).await,
        Ok(-2)
    );

    update_comments(&comments(), now).await.unwrap();
    remove_comment_ids(board, whole, &vec!["removed".into()].into(), now, "")
        .await
        .unwrap();
    update_article_comments_by_article_id(board, content_id, now)
        .await
        .unwrap();

    update_content_blocks(&content_blocks(), now).await.unwrap();
    update_man_content_blocks(&content_blocks(), now)
        .await
        .unwrap();

    let man_article_c = MAN_ARTICLE_C.get();
    man_article_c
        .create_only(&man_article_query(), &man_article())
        .await
        .unwrap();
    update_man_article_summaries(&[man_article_summary()], now)
        .await
        .unwrap();
    let man_content_id: ManArticleID = "D2/M.1234567890.A.ABC".into();
    update_man_article_content_info(board, &man_content_id, &man_content_info())
        .await
        .unwrap();
    update_man_article_content_mtime(board, &man_content_id, now)
        .await
        .unwrap();

    update_rank(board, whole, &"SYSOP".into(), -1, now)
        .await
        .unwrap();
    let query = bson_m! { USER_ARTICLE_USER_ID_B => "SYSOP".to_string() };
    let user_article_c = USER_ARTICLE_C.get();
    user_article_c
        .create_only(&query, &user_article())
        .await
        .unwrap();
}

/// `readRustArticles`
pub(super) async fn read_articles() {
    let (board, now) = (&board(), after(0));
    let whole: &ArticleID = &"whole".into();
    let content_id: &ArticleID = &"content".into();

    let query = article_query(board, whole);
    assert_eq!(ARTICLE_C.get().find_one(&query, None).await, Ok(article()));
    let summary = get_article_summary_with_regex(board, &"summary".into()).await;
    assert_eq!(summary, Ok(Some(article_summary("summary"))));
    let deleted = ArticleSummaryWithRegex {
        is_deleted: true,
        update_nano_ts: after(1),
        ..article_summary("deleted")
    };
    let summary = get_article_summary_with_regex(board, &"deleted".into()).await;
    assert_eq!(summary, Ok(Some(deleted)));
    let info = get_article_content_info(board, content_id, true).await;
    assert_eq!(info, Ok(Some(content_info())));
    let detail = ArticleDetailSummary {
        bboard_id: board.clone(),
        article_id: content_id.clone(),
        board_article_id: "1_board:content".into(),
        content_mtime: now,
        content_md5: "md5".into(),
        content_update_nano_ts: now,
        first_comments_md5: "first".into(),
        first_comments_last_time: now,
        first_comments_update_nano_ts: after(1),
        comments_update_nano_ts: now,
        ip: "127.0.0.1".into(),
        host: "臺灣".into(),
        bbs: "批踢踢實業坊".into(),
        rank: -2,
        ..Default::default()
    };
    let got = get_article_detail_summary(board, content_id).await;
    assert_eq!(got, Ok(Some(detail)));

    let mut expected = comments();
    expected[2].is_deleted = true;
    expected[2].update_nano_ts = now;
    let ids = expected.iter().map(|each| each.comment_id.clone());
    let got = get_comment_map_by_comment_ids(board, whole, &ids.collect())
        .await
        .unwrap();
    assert_eq!(got.len(), expected.len());
    for each in expected {
        assert_eq!(got.get(&each.comment_id), Some(&each));
    }

    let got = get_all_content_blocks(board, whole, &"content".into()).await;
    assert_eq!(got, Ok(content_blocks()));
    let got = get_all_man_content_blocks(board, &"whole".into(), &"content".into()).await;
    assert_eq!(got, Ok(content_blocks()));

    let man_article_c = MAN_ARTICLE_C.get();
    let got = man_article_c.find_one(&man_article_query(), None).await;
    assert_eq!(got, Ok(man_article()));
    let got = get_man_article_summaries(board, &"".into()).await;
    assert_eq!(got, Ok(vec![man_article_summary()].into()));
    let man_content_id: ManArticleID = "D2/M.1234567890.A.ABC".into();
    let got = get_man_article_content_info(board, &man_content_id, true).await;
    assert_eq!(got, Ok(Some(man_content_info())));
    let got = get_man_article_content_mtime(board, &man_content_id).await;
    assert_eq!(got.unwrap().unwrap().content_mtime, now);

    let query = bson_m! { RANK_OWNER_B => "SYSOP".to_string() };
    let rank = Rank {
        bboard_id: board.clone(),
        article_id: whole.clone(),
        owner: "SYSOP".into(),
        rank: -1,
        update_nano_ts: now,
    };
    assert_eq!(RANK_C.get().find_one(&query, None).await, Ok(rank));
    let query = bson_m! { USER_ARTICLE_USER_ID_B => "SYSOP".to_string() };
    let got = USER_ARTICLE_C.get().find_one(&query, None).await;
    assert_eq!(got, Ok(user_article()));
}
