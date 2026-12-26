use std::collections::{HashMap, HashSet};

use axum::response::Response;

use super::{
    ApiRequest, ApiResult, BoardReadableChecker, Context, DEFAULT_DESCENDING, DEFAULT_MAX_LIST,
    ERR_INVALID_LIMIT, Failure, OrFail, UserInfo, is_valid_limit, login_required_path_query,
};
use crate::apitypes::{
    ARTICLE_COMMENT_TYPE_COMMENT, ArticleComment, deserialize_article_comment_idx,
    deserialize_comment_idx, serialize_article_comment_idx, serialize_comment_idx,
};
use crate::go_struct;
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::UUserID;
use crate::schema::{
    ArticleSummary, CommentSummary, find_user_read_articles_by_board_article_ids,
    get_article_summaries_by_board_article_ids, get_basic_comment_summaries_by_owner_id,
};
use crate::types::{
    BoardArticleID, NanoTS, READ_STATUS_COMMENT_TIME, READ_STATUS_CREATE_TIME, READ_STATUS_MTIME,
    READ_STATUS_UNREAD, ReadStatus, to_board_article_id,
};

pub const LOAD_USER_COMMENTS_R: &str = "/user/:user_id/comments";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadUserCommentsParams {
        pub start_idx: String => StartIdx
            json:"start_idx,omitempty" form:"start_idx,omitempty" url:"start_idx,omitempty";
        pub descending: bool => Descending
            json:"desc,omitzero" form:"desc,omitempty" url:"desc,omitempty";
        pub max: isize => Max json:"limit,omitzero" form:"limit,omitempty" url:"limit,omitempty";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadUserCommentsPath {
        pub user_id: UUserID => UserID uri:"user_id";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadUserCommentsResult {
        pub list: Slice<Option<ArticleComment>> => List json:"list";
        pub next_idx: String => NextIdx json:"next_idx";

        pub token_user: UUserID => TokenUser json:"tokenuser,omitempty";
    }
}

impl LoadUserCommentsParams {
    /// `NewLoadUserCommentsParams`
    pub fn new() -> Self {
        LoadUserCommentsParams {
            descending: DEFAULT_DESCENDING,
            max: DEFAULT_MAX_LIST,
            ..Default::default()
        }
    }
}

pub async fn load_user_comments_wrapper(request: ApiRequest) -> Response {
    let params = LoadUserCommentsParams::new();
    let path = LoadUserCommentsPath::default();
    login_required_path_query(load_user_comments, params, path, request).await
}

pub async fn load_user_comments(
    _remote_addr: &str,
    user: &UserInfo,
    params: &LoadUserCommentsParams,
    path: &LoadUserCommentsPath,
    _c: &Context,
) -> ApiResult<LoadUserCommentsResult> {
    if !is_valid_limit(params.max) {
        return Err(Failure::new(400, ERR_INVALID_LIMIT));
    }

    let found = find_readable_comments(user, &path.user_id, params).await;
    let (comments, next_idx) = found.or_fail(500)?;

    let user_id = &user.user_id;
    let articles = CommentedArticles::find(user_id, &comments).await;
    let articles = articles.or_fail(500)?;

    Ok(LoadUserCommentsResult {
        list: articles.with_comments(&comments),
        next_idx: serialize_article_comment_idx(ARTICLE_COMMENT_TYPE_COMMENT, &next_idx),

        token_user: user_id.clone(),
    })
}

/// `loadUserComments`: reads on until there are enough comments in boards that `user` may read.
async fn find_readable_comments(
    user: &UserInfo,
    owner_id: &UUserID,
    params: &LoadUserCommentsParams,
) -> Result<(Vec<CommentSummary>, String)> {
    let limit = params.max as usize;
    let mut next_sort_time = NanoTS(0);
    if !params.start_idx.is_empty() {
        let (_, comment_idx) = deserialize_article_comment_idx(&params.start_idx)?;
        (next_sort_time, _) = deserialize_comment_idx(&comment_idx);
    }

    let mut boards = BoardReadableChecker::new(user);
    let mut comments = Vec::new();
    // The last round keeps the index of the round before.
    let mut next_idx = String::new();
    let mut n_to_scan = limit;
    let mut is_end_loop = false;
    while !is_end_loop && comments.len() < limit {
        let (start_time, n_before) = (next_sort_time, comments.len());
        let found = get_basic_comment_summaries_by_owner_id(
            owner_id,
            next_sort_time,
            params.descending,
            n_to_scan as isize + 1,
        );
        let mut found = found.await?.into_vec();
        match found.get(n_to_scan) {
            Some(next_comment) => {
                next_sort_time = next_comment.sort_time;
                next_idx = serialize_comment_idx(next_sort_time, &next_comment.comment_id);
                found.truncate(n_to_scan);
            }
            None => is_end_loop = true,
        }

        for each in found {
            if !boards.is_readable(&each.bboard_id).await {
                continue;
            }
            if comments.len() == limit {
                next_idx = serialize_comment_idx(each.sort_time, &each.comment_id);
                break;
            }
            comments.push(each);
        }

        // With this many items of the same time, the next round would start with them again.
        let is_same_start = !is_end_loop && next_sort_time == start_time;
        let is_nothing_new = comments.len() == n_before || n_to_scan > limit;
        if is_same_start && is_nothing_new && comments.len() < limit {
            comments.truncate(n_before);
            n_to_scan *= 2;
        } else {
            n_to_scan = limit;
        }
    }

    Ok((comments, next_idx))
}

/// The articles of some comments, and when the user has read them.
struct CommentedArticles {
    summaries: HashMap<BoardArticleID, ArticleSummary>,
    read_times: HashMap<BoardArticleID, NanoTS>,
}

impl CommentedArticles {
    /// `getArticleSummaryMapFromCommentSummaries`
    async fn find(user_id: &UUserID, comments: &[CommentSummary]) -> Result<Self> {
        let ids: HashSet<BoardArticleID> = comments.iter().map(board_article_id).collect();
        let ids: Slice<BoardArticleID> = ids.into_iter().collect();

        let summaries = get_article_summaries_by_board_article_ids(&ids).await?;
        let summaries = summaries.into_iter();
        let summaries = summaries.map(|each| (each.board_article_id.clone(), each));

        let read_articles = find_user_read_articles_by_board_article_ids(user_id, &ids).await?;
        let read_articles = read_articles.into_iter();
        let read_times =
            read_articles.map(|each| (each.board_article_id, each.read_update_nano_ts));

        Ok(CommentedArticles {
            summaries: summaries.collect(),
            read_times: read_times.collect(),
        })
    }

    /// `NewLoadUserCommentsResult`: a comment whose article is not in the db is left out.
    fn with_comments(&self, comments: &[CommentSummary]) -> Slice<Option<ArticleComment>> {
        let comments = comments.iter().filter_map(|each| {
            let id = board_article_id(each);
            let article = self.summaries.get(&id)?;
            let read_time = self.read_times.get(&id);
            Some(Some(ArticleComment {
                read: read_time.map_or(READ_STATUS_UNREAD, |read_time| {
                    read_status(*read_time, article, each)
                }),
                ..ArticleComment::from_comment(article, each)
            }))
        });
        comments.collect()
    }
}

fn board_article_id(comment: &CommentSummary) -> BoardArticleID {
    to_board_article_id(&comment.bboard_id, &comment.article_id)
}

fn read_status(
    read_time: NanoTS,
    article: &ArticleSummary,
    comment: &CommentSummary,
) -> ReadStatus {
    if read_time > article.mtime {
        READ_STATUS_MTIME
    } else if read_time > comment.sort_time {
        READ_STATUS_COMMENT_TIME
    } else if read_time > comment.create_time {
        READ_STATUS_CREATE_TIME
    } else {
        READ_STATUS_UNREAD
    }
}
