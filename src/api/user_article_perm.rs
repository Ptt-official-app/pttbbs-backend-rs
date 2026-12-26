use std::collections::BTreeMap;

use super::{
    ERR_INVALID_USER, ERR_NO_ARTICLE, UserBoardPermReadable, UserInfo,
    check_user_board_perm_readable,
};
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::{ArticleID, BBoardID, UUserID};
use crate::schema::{ArticlePermInfo, get_article_perm_info, get_articles_perm_info};

/// Whether the user may do something with each article. Articles that are not stored are not in it.
pub type ArticlePermMap = BTreeMap<ArticleID, Result<()>>;

pub async fn check_user_article_perm_readable(
    user: &UserInfo,
    board_id: &BBoardID,
    article_id: &ArticleID,
    is_check_board: bool,
) -> Result<()> {
    if is_check_board {
        check_user_board_perm_readable(user, board_id).await?;
    }
    let article_perm_info = get_article_perm_info(board_id, article_id).await?;
    let article_perm_info = article_perm_info.ok_or(ERR_NO_ARTICLE)?;
    if article_perm_info.is_deleted {
        return Err(ERR_NO_ARTICLE);
    }
    Ok(())
}

pub async fn check_user_article_perm_editable(
    user: &UserInfo,
    board_id: &BBoardID,
    article_id: &ArticleID,
    is_check_board: bool,
) -> Result<()> {
    if is_check_board {
        check_user_board_perm_readable(user, board_id).await?;
    }
    let article_perm_info = get_article_perm_info(board_id, article_id).await?;
    let article_perm_info = article_perm_info.ok_or(ERR_NO_ARTICLE)?;
    check_user_article_perm_editable_core(&user.user_id, &article_perm_info)
}

pub fn check_user_article_perm_editable_core(
    user_id: &UUserID,
    article_perm_info: &ArticlePermInfo,
) -> Result<()> {
    if article_perm_info.is_deleted {
        return Err(ERR_NO_ARTICLE);
    }
    if *user_id == article_perm_info.owner {
        return Ok(());
    }
    Err(ERR_INVALID_USER)
}

/// `user_board_perm` is that of `board_id`, or `None` to look it up.
pub async fn check_user_articles_perm_editable(
    user: &UserInfo,
    board_id: &BBoardID,
    article_ids: &Slice<ArticleID>,
    user_board_perm: Option<&UserBoardPermReadable>,
) -> Result<ArticlePermMap> {
    if user_board_perm.is_none() {
        check_user_board_perm_readable(user, board_id).await?;
    }
    let articles_perm_info = find_articles_perm_info(board_id, article_ids).await?;
    Ok(check_user_articles_perm_editable_core(
        &user.user_id,
        &articles_perm_info,
    ))
}

async fn find_articles_perm_info(
    board_id: &BBoardID,
    article_ids: &Slice<ArticleID>,
) -> Result<Slice<ArticlePermInfo>> {
    if article_ids.is_empty() {
        return Ok(Slice::default());
    }
    let articles_perm_info = get_articles_perm_info(board_id, article_ids).await?;
    if articles_perm_info.is_nil() {
        return Err(ERR_NO_ARTICLE);
    }
    Ok(articles_perm_info)
}

pub fn check_user_articles_perm_editable_core(
    user_id: &UUserID,
    articles_perm_info: &[ArticlePermInfo],
) -> ArticlePermMap {
    let editable = |each: &ArticlePermInfo| {
        let editable = check_user_article_perm_editable_core(user_id, each);
        (each.article_id.clone(), editable)
    };
    articles_perm_info.iter().map(editable).collect()
}

pub async fn check_user_article_perm_deletable(
    user: &UserInfo,
    board_id: &BBoardID,
    article_id: &ArticleID,
) -> Result<()> {
    let user_board_perm = check_user_board_perm_readable(user, board_id).await?;
    let article_perm_info = get_article_perm_info(board_id, article_id).await?;
    let article_perm_info = article_perm_info.ok_or(ERR_NO_ARTICLE)?;
    check_user_article_perm_deletable_core(&user.user_id, &article_perm_info, &user_board_perm)
}

pub fn check_user_article_perm_deletable_core(
    user_id: &UUserID,
    article_perm_info: &ArticlePermInfo,
    user_board_perm: &UserBoardPermReadable,
) -> Result<()> {
    if article_perm_info.is_deleted {
        return Err(ERR_NO_ARTICLE);
    }
    if *user_id == article_perm_info.owner || user_board_perm.is_bm || user_board_perm.is_sysop {
        return Ok(());
    }
    Err(ERR_INVALID_USER)
}

/// `user_board_perm` is that of `board_id`, or `None` to look it up.
pub async fn check_user_articles_perm_deletable(
    user: &UserInfo,
    board_id: &BBoardID,
    article_ids: &Slice<ArticleID>,
    user_board_perm: Option<&UserBoardPermReadable>,
) -> Result<ArticlePermMap> {
    let user_board_perm = match user_board_perm {
        Some(user_board_perm) => user_board_perm.clone(),
        None => check_user_board_perm_readable(user, board_id).await?,
    };
    let articles_perm_info = find_articles_perm_info(board_id, article_ids).await?;
    Ok(check_user_articles_perm_deletable_core(
        &user.user_id,
        &articles_perm_info,
        &user_board_perm,
    ))
}

pub fn check_user_articles_perm_deletable_core(
    user_id: &UUserID,
    articles_perm_info: &[ArticlePermInfo],
    user_board_perm: &UserBoardPermReadable,
) -> ArticlePermMap {
    let deletable = |each: &ArticlePermInfo| {
        let deletable = check_user_article_perm_deletable_core(user_id, each, user_board_perm);
        (each.article_id.clone(), deletable)
    };
    articles_perm_info.iter().map(deletable).collect()
}

/// Which articles are editable, and which ones are deletable. `user_board_perm` is that of
/// `board_id`, or `None` to look it up.
pub async fn check_user_articles_perm_editable_deletable(
    user: &UserInfo,
    board_id: &BBoardID,
    article_ids: &Slice<ArticleID>,
    user_board_perm: Option<&UserBoardPermReadable>,
) -> Result<(ArticlePermMap, ArticlePermMap)> {
    let user_board_perm = match user_board_perm {
        Some(user_board_perm) => user_board_perm.clone(),
        None => check_user_board_perm_readable(user, board_id).await?,
    };
    let articles_perm_info = find_articles_perm_info(board_id, article_ids).await?;
    let user_id = &user.user_id;
    Ok((
        check_user_articles_perm_editable_core(user_id, &articles_perm_info),
        check_user_articles_perm_deletable_core(user_id, &articles_perm_info, &user_board_perm),
    ))
}
