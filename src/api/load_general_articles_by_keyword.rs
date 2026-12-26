use super::{
    ApiResult, ArticlePerms, Context, ERR_INVALID_LIMIT, ERR_TOO_MANY_KEYWORDS, Failure,
    LoadGeneralArticlesParams, LoadGeneralArticlesPath, LoadGeneralArticlesResult, OrFail,
    UserInfo, article_list, board_id_err_to_status_code, check_read_articles,
    check_user_board_perm_readable, is_valid_limit, to_board_id,
};
use crate::pttbbs::bbs::{ArticleID, deserialize_article_idx_str};
use crate::schema::get_article_summaries_by_regex;
use crate::types::{NanoTS, strings_split_as_rune, time4_to_nano_ts};

/// Caps the space-separated terms of a title search: every term becomes a clause of the Mongo
/// query, which is repeated for each scan round.
pub const MAX_ARTICLE_KEYWORDS: usize = 10;

pub async fn load_general_articles_by_keyword(
    _remote_addr: &str,
    user: &UserInfo,
    params: &LoadGeneralArticlesParams,
    path: &LoadGeneralArticlesPath,
    _c: &Context,
) -> ApiResult<LoadGeneralArticlesResult> {
    if !is_valid_limit(params.max) {
        return Err(Failure::new(400, ERR_INVALID_LIMIT));
    }
    let keyword_list = strings_split_as_rune(&params.keyword, ' ');
    if keyword_list.len() > MAX_ARTICLE_KEYWORDS {
        return Err(Failure::new(400, ERR_TOO_MANY_KEYWORDS));
    }

    let user_id = &user.user_id;
    let board_id = to_board_id(&path.fboard_id).await;
    let board_id = board_id.map_err(|e| Failure::new(board_id_err_to_status_code(&e), e))?;

    // check board permission
    let user_board_perm = check_user_board_perm_readable(user, &board_id).await;
    let user_board_perm = user_board_perm.or_fail(403)?;

    // get article-summaries
    let mut create_nano_ts = NanoTS(0);
    let mut article_id = ArticleID::default();
    if !params.start_idx.is_empty() {
        let create_time;
        (create_time, article_id) = deserialize_article_idx_str(&params.start_idx).or_fail(400)?;
        create_nano_ts = time4_to_nano_ts(create_time);
    }
    let found = get_article_summaries_by_regex(
        &board_id,
        &keyword_list,
        create_nano_ts,
        &article_id,
        params.descending,
        params.max + 1,
    );
    let (articles, scan_next_idx) = found.await.or_fail(500)?;
    let mut articles = articles.into_vec();

    // check article permission
    let perms = ArticlePerms::check(user, &board_id, &articles, &user_board_perm).await;
    let perms = perms.or_fail(500)?;

    // the scan may stop before filling a page: continue from where it stopped.
    let next_article = articles.get(params.max as usize);
    let next_idx = next_article.map_or(scan_next_idx, |next_article| next_article.idx.clone());
    articles.truncate(params.max as usize);

    let read_articles = check_read_articles(user_id, &board_id, &articles).await;
    let read_articles = read_articles.or_fail(500)?;

    Ok(LoadGeneralArticlesResult {
        list: article_list(&articles, &read_articles, &perms, user_id),
        next_idx,
        token_user: user_id.clone(),
    })
}
