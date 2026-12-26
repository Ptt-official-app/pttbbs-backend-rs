use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, DEFAULT_MAX_ARTICLE_BLOCK_LIST, ERR_INVALID_LIMIT, Failure,
    OrFail, UserInfo, board_id_err_to_status_code, check_user_article_perm_readable,
    is_valid_limit, login_required_path_query, to_board_id, try_get_article_content_info,
};
use crate::apitypes::{FArticleID, FBoardID, deserialize_content_idx, serialize_content_idx};
use crate::go_struct;
use crate::gocompat::error::Result;
use crate::gocompat::{GoString, Slice};
use crate::pttbbs::bbs::{ArticleID, BBoardID, UUserID};
use crate::pttbbs::ptttype::{FileMode, SubjectType};
use crate::schema::{
    ArticleDetailSummary, ContentBlock, get_article_detail_summary, get_content_blocks,
};
use crate::types::{ContentID, Rune, Time8};

pub const GET_ARTICLE_BLOCKS_R: &str = "/board/:bid/articleblocks/:aid";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct GetArticleBlocksParams {
        pub start_idx: String => StartIdx
            json:"start_idx,omitempty" form:"start_idx,omitempty" url:"start_idx,omitempty";
        pub max: isize => Max json:"limit,omitzero" form:"limit,omitempty" url:"limit,omitempty";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct GetArticleBlocksPath {
        pub fboard_id: FBoardID => FBoardID uri:"bid";
        pub farticle_id: FArticleID => FArticleID uri:"aid";
    }

    /// Only the first page has the fields of the article.
    #[derive(Debug, Clone, PartialEq)]
    pub struct GetArticleBlocksResult {
        pub content: Slice<Slice<Option<Rune>>> => Content json:"content,omitempty";

        pub is_deleted: bool => IsDeleted json:"deleted,omitzero";
        pub create_time: Time8 => CreateTime json:"create_time,omitzero";
        pub mtime: Time8 => MTime json:"modified,omitzero";
        pub recommend: isize => Recommend json:"recommend,omitzero";
        pub n_comments: isize => NComments json:"n_comments,omitzero";
        pub owner: UUserID => Owner json:"owner,omitempty";
        pub nickname: String => Nickname json:"nickname,omitempty";
        pub title: String => Title json:"title,omitempty";
        pub money: isize => Money json:"money,omitzero";
        /// can be: R: 轉, \[class\]
        pub class: String => Class json:"class,omitempty";
        pub filemode: FileMode => Filemode json:"mode,omitzero";
        pub subject_type: SubjectType => SubjectType json:"subject_type";

        pub ip: GoString => IP json:"ip,omitempty";
        /// ip 的中文呈現, 外國則為國家.
        pub host: GoString => Host json:"host,omitempty";
        pub bbs: GoString => BBS json:"bbs,omitempty";

        /// 評價
        pub rank: isize => Rank json:"rank,omitzero";

        pub next_idx: String => NextIdx json:"next_idx";

        pub token_user: UUserID => TokenUser json:"tokenuser";
    }
}

impl GetArticleBlocksParams {
    /// `NewGetArticleBlocksParams`
    pub fn new() -> Self {
        GetArticleBlocksParams {
            max: DEFAULT_MAX_ARTICLE_BLOCK_LIST,
            ..Default::default()
        }
    }
}

pub async fn get_article_blocks_wrapper(request: ApiRequest) -> Response {
    let params = GetArticleBlocksParams::new();
    let path = GetArticleBlocksPath::default();
    login_required_path_query(get_article_blocks, params, path, request).await
}

pub async fn get_article_blocks(
    _remote_addr: &str,
    user: &UserInfo,
    params: &GetArticleBlocksParams,
    path: &GetArticleBlocksPath,
    c: &Context,
) -> ApiResult<GetArticleBlocksResult> {
    if !is_valid_limit(params.max) {
        return Err(Failure::new(400, ERR_INVALID_LIMIT));
    }

    let user_id = &user.user_id;
    let board_id = to_board_id(&path.fboard_id).await;
    let board_id = board_id.map_err(|e| Failure::new(board_id_err_to_status_code(&e), e))?;
    let article_id = path.farticle_id.to_article_id();

    // check permission
    let readable = check_user_article_perm_readable(user, &board_id, &article_id, true).await;
    readable.or_fail(403)?;

    if params.start_idx.is_empty() {
        try_get_article_content_info(user_id, &board_id, &article_id, c, false, false, false)
            .await?;
    }

    let start = find_start(&board_id, &article_id, &params.start_idx).await;
    let (content_id, content_idx, summary) = start.or_fail(400)?;

    let limit = params.max as i64 + 1;
    let blocks = get_content_blocks(&board_id, &article_id, &content_id, content_idx, limit).await;
    let (content, next_idx) = content_page(blocks.or_fail(500)?, &content_id, params.max);

    let summary = summary.unwrap_or_default();
    Ok(GetArticleBlocksResult {
        content,
        next_idx,

        is_deleted: summary.is_deleted,
        create_time: summary.create_time.to_time8(),
        mtime: summary.mtime.to_time8(),
        recommend: summary.recommend,
        n_comments: summary.n_comments,
        owner: summary.owner,
        title: summary.title,
        money: summary.money,
        class: summary.class,
        filemode: summary.filemode,
        ip: summary.ip,
        host: summary.host,
        bbs: summary.bbs,
        rank: summary.rank,
        subject_type: summary.subject_type,

        token_user: user_id.clone(),
        ..Default::default()
    })
}

/// `getArticleBlocksContentBlocksDeserializeContentIdx`: which blocks come next, and the article if
/// they are the first ones.
async fn find_start(
    board_id: &BBoardID,
    article_id: &ArticleID,
    start_idx: &str,
) -> Result<(ContentID, isize, Option<ArticleDetailSummary>)> {
    if !start_idx.is_empty() {
        let (content_id, content_idx) = deserialize_content_idx(start_idx)?;
        return Ok((content_id, content_idx, None));
    }
    let summary = get_article_detail_summary(board_id, article_id).await?;
    let summary = summary.expect("the article is not in the db");
    Ok((summary.content_id.clone(), 0, Some(summary)))
}

/// The lines of the first `max` blocks, and the index of the block after them.
pub(super) fn content_page(
    blocks: Slice<ContentBlock>,
    content_id: &ContentID,
    max: isize,
) -> (Slice<Slice<Option<Rune>>>, String) {
    let mut blocks = blocks.into_vec();
    let mut next_idx = String::new();
    if let Some(next_block) = blocks.get(max as usize) {
        next_idx = serialize_content_idx(content_id, next_block.idx);
        blocks.truncate(max as usize);
    }

    // Like in Go, this stays nil without any line.
    let mut content = Slice::default();
    content.extend(blocks.into_iter().flat_map(|each| each.content));
    (content, next_idx)
}
