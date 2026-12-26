use axum::response::Response;

use super::{
    ApiRequest, ApiResult, ArticlePermMap, Context, DEFAULT_DESCENDING, DEFAULT_MAX_LIST,
    ERR_INVALID_LIMIT, Failure, OrFail, UserBoardPermReadable, UserInfo, UserReadArticleMap,
    board_id_err_to_status_code, check_user_articles_perm_editable_deletable,
    check_user_board_perm_readable, is_valid_limit, load_general_articles_by_keyword,
    login_required_path_query, to_board_id,
};
use crate::apitypes::{ArticleSummary, FBoardID};
use crate::go_struct;
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::{ArticleID, BBoardID, UUserID};
use crate::schema::{
    self, UserReadBoard, find_user_read_articles, get_article_summaries, update_user_read_board,
};
use crate::types::now_nano_ts;

pub const LOAD_GENERAL_ARTICLES_R: &str = "/board/:bid/articles";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadGeneralArticlesParams {
        pub keyword: String => Keyword
            json:"title,omitempty" form:"title,omitempty" url:"title,omitempty";
        pub start_idx: String => StartIdx
            json:"start_idx,omitempty" form:"start_idx,omitempty" url:"start_idx,omitempty";
        pub max: isize => Max json:"limit,omitzero" form:"limit,omitempty" url:"limit,omitempty";
        pub descending: bool => Descending
            json:"desc,omitzero" form:"desc,omitempty" url:"desc,omitempty";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadGeneralArticlesPath {
        pub fboard_id: FBoardID => FBoardID uri:"bid";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadGeneralArticlesResult {
        pub list: Slice<Option<ArticleSummary>> => List json:"list";
        pub next_idx: String => NextIdx json:"next_idx";

        pub token_user: UUserID => TokenUser json:"tokenuser,omitempty";
    }
}

impl LoadGeneralArticlesParams {
    /// `NewLoadGeneralArticlesParams`
    pub fn new() -> Self {
        LoadGeneralArticlesParams {
            max: DEFAULT_MAX_LIST,
            descending: DEFAULT_DESCENDING,
            ..Default::default()
        }
    }
}

pub async fn load_general_articles_wrapper(request: ApiRequest) -> Response {
    let params = LoadGeneralArticlesParams::new();
    let path = LoadGeneralArticlesPath::default();
    login_required_path_query(load_general_articles, params, path, request).await
}

pub async fn load_general_articles(
    remote_addr: &str,
    user: &UserInfo,
    params: &LoadGeneralArticlesParams,
    path: &LoadGeneralArticlesPath,
    c: &Context,
) -> ApiResult<LoadGeneralArticlesResult> {
    if !is_valid_limit(params.max) {
        return Err(Failure::new(400, ERR_INVALID_LIMIT));
    }
    if !params.keyword.is_empty() {
        return load_general_articles_by_keyword(remote_addr, user, params, path, c).await;
    }

    let user_id = &user.user_id;
    let board_id = to_board_id(&path.fboard_id).await;
    let board_id = board_id.map_err(|e| Failure::new(board_id_err_to_status_code(&e), e))?;

    // check board permission
    let user_board_perm = check_user_board_perm_readable(user, &board_id).await;
    let user_board_perm = user_board_perm.or_fail(403)?;

    // backend load-general-articles
    let (start_idx, descending) = (&params.start_idx, params.descending);
    let articles = get_article_summaries(&board_id, start_idx, descending, params.max + 1).await;
    let mut articles = articles.or_fail(500)?.into_vec();

    // check article permission
    let perms = ArticlePerms::check(user, &board_id, &articles, &user_board_perm).await;
    let perms = perms.or_fail(500)?;

    let next_article = articles.get(params.max as usize);
    let next_idx = next_article.map_or_else(String::new, |next_article| next_article.idx.clone());
    articles.truncate(params.max as usize);

    let read_articles = check_read_articles(user_id, &board_id, &articles).await;
    let read_articles = read_articles.or_fail(500)?;

    let result = LoadGeneralArticlesResult {
        list: article_list(&articles, &read_articles, &perms, user_id),
        next_idx,
        token_user: user_id.clone(),
    };

    // update user_read_board if is-newest
    let is_newest = if descending {
        start_idx.is_empty()
    } else {
        result.next_idx.is_empty()
    };
    if is_newest {
        update_user_read_board(&UserReadBoard {
            user_id: user_id.clone(),
            bboard_id: board_id,
            read_update_nano_ts: now_nano_ts(),
        })
        .await
        .or_fail(500)?;
    }

    Ok(result)
}

/// What the user may do with the articles of a list.
pub(super) struct ArticlePerms {
    editable: ArticlePermMap,
    deletable: ArticlePermMap,
}

impl ArticlePerms {
    pub(super) async fn check(
        user: &UserInfo,
        board_id: &BBoardID,
        articles: &[schema::ArticleSummary],
        user_board_perm: &UserBoardPermReadable,
    ) -> Result<Self> {
        let article_ids = article_ids(articles);
        let user_board_perm = Some(user_board_perm);
        let perms = check_user_articles_perm_editable_deletable(
            user,
            board_id,
            &article_ids,
            user_board_perm,
        );
        let (editable, deletable) = perms.await?;
        Ok(ArticlePerms {
            editable,
            deletable,
        })
    }
}

fn article_ids(articles: &[schema::ArticleSummary]) -> Slice<ArticleID> {
    let articles = articles.iter();
    articles.map(|each| each.article_id.clone()).collect()
}

/// `checkReadArticles`: an article counts as read when the user has read it after its creation.
///
/// no need to update db, because we don't read the article yet.
pub(super) async fn check_read_articles(
    user_id: &UUserID,
    board_id: &BBoardID,
    articles: &[schema::ArticleSummary],
) -> Result<UserReadArticleMap> {
    let found = find_user_read_articles(user_id, board_id, &article_ids(articles)).await?;
    let is_read = found.iter().filter_map(|each| {
        let mut articles = articles.iter();
        let article = articles.find(|article| article.article_id == each.article_id)?;
        let is_read = each.read_update_nano_ts > article.create_time;
        Some((each.article_id.clone(), is_read))
    });
    Ok(is_read.collect())
}

/// The articles for the frontend. `token_user` is in each of them.
pub(super) fn article_list(
    articles: &[schema::ArticleSummary],
    read_articles: &UserReadArticleMap,
    perms: &ArticlePerms,
    token_user: &UUserID,
) -> Slice<Option<ArticleSummary>> {
    let is_allowed =
        |perms: &ArticlePermMap, each: &ArticleID| perms.get(each).is_some_and(Result::is_ok);
    let list = articles.iter().map(|each| {
        let id = &each.article_id;
        Some(ArticleSummary {
            read: read_articles.get(id).is_some_and(|is_read| *is_read),
            editable: is_allowed(&perms.editable, id),
            deletable: is_allowed(&perms.deletable, id),
            ..ArticleSummary::new(each, token_user)
        })
    });
    list.collect()
}
