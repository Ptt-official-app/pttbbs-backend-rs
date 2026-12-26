use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, DEFAULT_MAX_ARTICLE_BLOCK_LIST, ERR_INVALID_LIMIT, Failure,
    OrFail, UserInfo, board_id_err_to_status_code, check_user_board_perm_readable, content_page,
    is_valid_limit, login_required_path_query, to_board_id, try_get_man_article_content_info,
    without_leading_slash,
};
use crate::apitypes::{FArticleID, FBoardID, deserialize_content_idx};
use crate::go_struct;
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::{BBoardID, UUserID};
use crate::schema::{
    ManArticleDetailSummary, get_man_article_detail_summary, get_man_content_blocks,
};
use crate::types::{ContentID, ManArticleID, Rune, Time8};

pub const GET_MAN_ARTICLE_BLOCKS_R: &str = "/board/:bid/manualblocks/*aid";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct GetManArticleBlocksParams {
        pub start_idx: String => StartIdx
            json:"start_idx,omitempty" form:"start_idx,omitempty" url:"start_idx,omitempty";
        pub max: isize => Max json:"limit,omitzero" form:"limit,omitempty" url:"limit,omitempty";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct GetManArticleBlocksPath {
        pub fboard_id: FBoardID => FBoardID uri:"bid";
        pub farticle_id: FArticleID => FArticleID uri:"aid";
    }

    /// Only the first page has the fields of the article.
    #[derive(Debug, Clone, PartialEq)]
    pub struct GetManArticleBlocksResult {
        pub content: Slice<Slice<Option<Rune>>> => Content json:"content,omitempty";

        pub is_deleted: bool => IsDeleted json:"deleted,omitzero";
        pub create_time: Time8 => CreateTime json:"create_time,omitzero";
        pub mtime: Time8 => MTime json:"modified,omitzero";
        pub title: String => Title json:"title,omitempty";

        pub next_idx: String => NextIdx json:"next_idx";

        pub token_user: UUserID => TokenUser json:"tokenuser";
    }
}

impl GetManArticleBlocksParams {
    /// `NewGetManArticleBlocksParams`
    pub fn new() -> Self {
        GetManArticleBlocksParams {
            max: DEFAULT_MAX_ARTICLE_BLOCK_LIST,
            ..Default::default()
        }
    }
}

pub async fn get_man_article_blocks_wrapper(request: ApiRequest) -> Response {
    let params = GetManArticleBlocksParams::new();
    let path = GetManArticleBlocksPath::default();
    login_required_path_query(get_man_article_blocks, params, path, request).await
}

pub async fn get_man_article_blocks(
    _remote_addr: &str,
    user: &UserInfo,
    params: &GetManArticleBlocksParams,
    path: &GetManArticleBlocksPath,
    c: &Context,
) -> ApiResult<GetManArticleBlocksResult> {
    if !is_valid_limit(params.max) {
        return Err(Failure::new(400, ERR_INVALID_LIMIT));
    }

    let user_id = &user.user_id;
    let board_id = to_board_id(&path.fboard_id).await;
    let board_id = board_id.map_err(|e| Failure::new(board_id_err_to_status_code(&e), e))?;
    let article_id = without_leading_slash(&path.farticle_id).to_man_article_id();

    // check board permission
    check_user_board_perm_readable(user, &board_id)
        .await
        .or_fail(403)?;

    if params.start_idx.is_empty() {
        try_get_man_article_content_info(user_id, &board_id, &article_id, c, false, false)
            .await
            .or_fail(500)?;
    }

    let start = find_start(&board_id, &article_id, &params.start_idx).await;
    let (content_id, content_idx, summary) = start.or_fail(400)?;

    let limit = params.max as i64 + 1;
    let blocks = get_man_content_blocks(&board_id, &article_id, &content_id, content_idx, limit);
    let blocks = blocks.await.or_fail(500)?;
    let (content, next_idx) = content_page(blocks, &content_id, params.max);

    let summary = summary.unwrap_or_default();
    Ok(GetManArticleBlocksResult {
        content,
        next_idx,

        is_deleted: summary.is_deleted,
        create_time: summary.create_time.to_time8(),
        mtime: summary.mtime.to_time8(),
        title: summary.title,

        token_user: user_id.clone(),
    })
}

/// `getManArticleBlocksContentBlocksDeserializeContentIdx`: which blocks come next, and the article
/// if they are the first ones.
async fn find_start(
    board_id: &BBoardID,
    article_id: &ManArticleID,
    start_idx: &str,
) -> Result<(ContentID, isize, Option<ManArticleDetailSummary>)> {
    if !start_idx.is_empty() {
        let (content_id, content_idx) = deserialize_content_idx(start_idx)?;
        return Ok((content_id, content_idx, None));
    }
    let summary = get_man_article_detail_summary(board_id, article_id).await?;
    let summary = summary.expect("the article is not in the db");
    Ok((summary.content_id.clone(), 0, Some(summary)))
}
