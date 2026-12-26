use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, DEFAULT_DESCENDING, DEFAULT_MAX_LIST, ERR_INVALID_LIMIT,
    Failure, OrFail, UserInfo, board_id_err_to_status_code, check_user_article_perm_readable,
    is_valid_limit, login_required_path_query, to_board_id,
};
use crate::apitypes::{
    Comment, FArticleID, FBoardID, deserialize_comment_idx, serialize_comment_idx,
};
use crate::go_struct;
use crate::gocompat::Slice;
use crate::pttbbs::bbs::UUserID;
use crate::schema::{self, get_comments};

pub const LOAD_ARTICLE_COMMENTS_R: &str = "/board/:bid/article/:aid/comments";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadArticleCommentsParams {
        pub start_idx: String => StartIdx
            json:"start_idx,omitempty" form:"start_idx,omitempty" url:"start_idx,omitempty";
        pub descending: bool => Descending
            json:"desc,omitzero" form:"desc,omitempty" url:"desc,omitempty";
        pub max: isize => Max json:"limit,omitzero" form:"limit,omitempty" url:"limit,omitempty";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadArticleCommentsPath {
        pub fboard_id: FBoardID => FBoardID uri:"bid";
        pub farticle_id: FArticleID => FArticleID uri:"aid";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadArticleCommentsResult {
        pub list: Slice<Option<Comment>> => List json:"list";
        pub next_idx: String => NextIdx json:"next_idx";

        pub token_user: UUserID => TokenUser json:"tokenuser,omitempty";
    }
}

impl LoadArticleCommentsParams {
    /// `NewLoadArticleCommentsParams`
    pub fn new() -> Self {
        LoadArticleCommentsParams {
            descending: DEFAULT_DESCENDING,
            max: DEFAULT_MAX_LIST,
            ..Default::default()
        }
    }
}

pub async fn load_article_comments_wrapper(request: ApiRequest) -> Response {
    let params = LoadArticleCommentsParams::new();
    let path = LoadArticleCommentsPath::default();
    login_required_path_query(load_article_comments, params, path, request).await
}

pub async fn load_article_comments(
    _remote_addr: &str,
    user: &UserInfo,
    params: &LoadArticleCommentsParams,
    path: &LoadArticleCommentsPath,
    _c: &Context,
) -> ApiResult<LoadArticleCommentsResult> {
    if !is_valid_limit(params.max) {
        return Err(Failure::new(400, ERR_INVALID_LIMIT));
    }

    let board_id = to_board_id(&path.fboard_id).await;
    let board_id = board_id.map_err(|e| Failure::new(board_id_err_to_status_code(&e), e))?;
    let article_id = path.farticle_id.to_article_id();

    // check permission
    let readable = check_user_article_perm_readable(user, &board_id, &article_id, true).await;
    readable.or_fail(403)?;

    // get comments
    let (sort_nano_ts, comment_id) = deserialize_comment_idx(&params.start_idx);
    let comments = get_comments(
        &board_id,
        &article_id,
        sort_nano_ts,
        &comment_id,
        params.descending,
        params.max + 1,
    );
    let mut comments = comments.await.or_fail(500)?.into_vec();
    let next_comment = comments.get(params.max as usize).cloned();
    comments.truncate(params.max as usize);

    Ok(LoadArticleCommentsResult::new(
        &comments,
        next_comment.as_ref(),
        &user.user_id,
    ))
}

impl LoadArticleCommentsResult {
    pub fn new(
        comments_db: &[schema::Comment],
        next_comment: Option<&schema::Comment>,
        user_id: &UUserID,
    ) -> Self {
        let next_idx = next_comment.map_or_else(String::new, |next_comment| {
            serialize_comment_idx(next_comment.sort_time, &next_comment.comment_id)
        });
        let nobody = UUserID::default();
        let comments = comments_db.iter();
        LoadArticleCommentsResult {
            list: comments
                .map(|each| Some(Comment::new(each, &nobody)))
                .collect(),
            next_idx,
            token_user: user_id.clone(),
        }
    }
}
