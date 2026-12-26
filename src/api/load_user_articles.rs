use std::collections::HashMap;

use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, DEFAULT_DESCENDING, DEFAULT_MAX_LIST, ERR_INVALID_LIMIT,
    Failure, OrFail, UserInfo, check_user_board_perm_readable, is_valid_limit,
    login_required_path_query,
};
use crate::apitypes::ArticleSummary;
use crate::go_struct;
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::{BBoardID, UUserID, deserialize_article_idx_str};
use crate::schema::{
    self, find_user_read_articles_by_board_article_ids, get_article_summaries_by_owner_id,
};
use crate::types::{BoardArticleID, NanoTS, time4_to_nano_ts, to_board_article_id};

pub const LOAD_USER_ARTICLES_R: &str = "/user/:user_id/articles";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadUserArticlesParams {
        pub start_idx: String => StartIdx
            json:"start_idx,omitempty" form:"start_idx,omitempty" url:"start_idx,omitempty";
        pub descending: bool => Descending
            json:"desc,omitzero" form:"desc,omitempty" url:"desc,omitempty";
        pub max: isize => Max json:"limit,omitzero" form:"limit,omitempty" url:"limit,omitempty";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadUserArticlesPath {
        pub user_id: UUserID => UserID uri:"user_id";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadUserArticlesResult {
        pub list: Slice<Option<ArticleSummary>> => List json:"list";
        pub next_idx: String => NextIdx json:"next_idx";

        pub token_user: UUserID => TokenUser json:"tokenuser,omitempty";
    }
}

impl LoadUserArticlesParams {
    /// `NewUserArticlesParams`
    pub fn new() -> Self {
        LoadUserArticlesParams {
            descending: DEFAULT_DESCENDING,
            max: DEFAULT_MAX_LIST,
            ..Default::default()
        }
    }
}

pub async fn load_user_articles_wrapper(request: ApiRequest) -> Response {
    let params = LoadUserArticlesParams::new();
    let path = LoadUserArticlesPath::default();
    login_required_path_query(load_user_articles, params, path, request).await
}

pub async fn load_user_articles(
    _remote_addr: &str,
    user: &UserInfo,
    params: &LoadUserArticlesParams,
    path: &LoadUserArticlesPath,
    _c: &Context,
) -> ApiResult<LoadUserArticlesResult> {
    if !is_valid_limit(params.max) {
        return Err(Failure::new(400, ERR_INVALID_LIMIT));
    }

    let found = find_readable_articles(user, &path.user_id, params).await;
    let (articles, next_idx) = found.or_fail(500)?;

    let user_id = &user.user_id;
    let read_articles = check_read_user_board_articles(user_id, &articles).await;
    let read_articles = read_articles.or_fail(500)?;

    let nobody = UUserID::default();
    let list = articles.iter().map(|each| {
        let board_article_id = to_board_article_id(&each.bboard_id, &each.article_id);
        let is_read = read_articles.get(&board_article_id);
        Some(ArticleSummary {
            read: is_read.is_some_and(|is_read| *is_read),
            ..ArticleSummary::new(each, &nobody)
        })
    });
    Ok(LoadUserArticlesResult {
        list: list.collect(),
        next_idx,

        token_user: user_id.clone(),
    })
}

/// `loadUserArticles`: reads on until there are enough articles that `user` may read.
async fn find_readable_articles(
    user: &UserInfo,
    owner_id: &UUserID,
    params: &LoadUserArticlesParams,
) -> Result<(Vec<schema::ArticleSummary>, String)> {
    let limit = params.max as usize;
    let mut next_create_time = NanoTS(0);
    if !params.start_idx.is_empty() {
        let (create_time, _) = deserialize_article_idx_str(&params.start_idx)?;
        next_create_time = time4_to_nano_ts(create_time);
    }

    let mut boards = BoardReadableChecker::new(user);
    let mut articles = Vec::new();
    let mut next_idx = String::new();
    let mut n_to_scan = limit;
    let mut is_end_loop = false;
    while !is_end_loop && articles.len() < limit {
        let (start_time, n_before) = (next_create_time, articles.len());
        let found = get_article_summaries_by_owner_id(
            owner_id,
            next_create_time,
            params.descending,
            n_to_scan as isize + 1,
        );
        let mut found = found.await?.into_vec();
        match found.get(n_to_scan) {
            Some(next_article) => {
                next_create_time = next_article.create_time;
                next_idx = next_article.idx.clone();
                found.truncate(n_to_scan);
            }
            None => {
                is_end_loop = true;
                next_idx = String::new();
            }
        }

        for each in found {
            if !boards.is_readable(&each.bboard_id).await {
                continue;
            }
            if articles.len() == limit {
                next_idx = each.idx;
                break;
            }
            articles.push(each);
        }

        // With this many items of the same time, the next round would start with them again.
        let is_same_start = !is_end_loop && next_create_time == start_time;
        let is_nothing_new = articles.len() == n_before || n_to_scan > limit;
        if is_same_start && is_nothing_new && articles.len() < limit {
            articles.truncate(n_before);
            n_to_scan *= 2;
        } else {
            n_to_scan = limit;
        }
    }

    Ok((articles, next_idx))
}

/// `newBoardReadableChecker`: remembers which boards the user may read. A board whose permissions
/// cannot be looked up is not readable.
pub(super) struct BoardReadableChecker<'a> {
    user: &'a UserInfo,
    readable: HashMap<BBoardID, bool>,
}

impl<'a> BoardReadableChecker<'a> {
    pub(super) fn new(user: &'a UserInfo) -> Self {
        BoardReadableChecker {
            user,
            readable: HashMap::new(),
        }
    }

    pub(super) async fn is_readable(&mut self, board_id: &BBoardID) -> bool {
        if let Some(is_readable) = self.readable.get(board_id) {
            return *is_readable;
        }
        let readable = check_user_board_perm_readable(self.user, board_id).await;
        self.readable.insert(board_id.clone(), readable.is_ok());
        readable.is_ok()
    }
}

/// `checkReadUserBoardArticles`: an article counts as read when the user has read it after its
/// creation.
///
/// no need to update db, because we don't read the article yet.
async fn check_read_user_board_articles(
    user_id: &UUserID,
    articles: &[schema::ArticleSummary],
) -> Result<HashMap<BoardArticleID, bool>> {
    let create_times: HashMap<BoardArticleID, NanoTS> = articles
        .iter()
        .map(|each| {
            let id = to_board_article_id(&each.bboard_id, &each.article_id);
            (id, each.create_time)
        })
        .collect();
    let ids = create_times.keys().cloned().collect();
    let found = find_user_read_articles_by_board_article_ids(user_id, &ids).await?;
    let is_read = found.into_iter().filter_map(|each| {
        let create_time = create_times.get(&each.board_article_id)?;
        let is_read = each.read_update_nano_ts > *create_time;
        Some((each.board_article_id, is_read))
    });
    Ok(is_read.collect())
}
