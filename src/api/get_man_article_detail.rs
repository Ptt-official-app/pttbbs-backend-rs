use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, Failure, NoParams, OrFail, UserInfo,
    board_id_err_to_status_code, check_user_board_perm_readable, login_required_path_query,
    to_board_id, try_get_man_article_content_info,
};
use crate::apitypes::{FArticleID, FBoardID, to_farticle_id_from_man_article_id};
use crate::go_struct;
use crate::gocompat::Slice;
use crate::pttbbs::bbs::UUserID;
use crate::types::{Rune, Time8};

pub const GET_MAN_ARTICLE_R: &str = "/board/:bid/manual/*aid";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct GetManArticleDetailPath {
        pub fboard_id: FBoardID => FBoardID uri:"bid";
        pub farticle_id: FArticleID => FArticleID uri:"aid";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct GetManArticleDetailResult {
        pub bboard_id: FBoardID => BBoardID json:"bid";
        pub article_id: FArticleID => ArticleID json:"aid";
        pub level_idx: FArticleID => LevelIdx json:"level_idx";
        pub is_deleted: bool => IsDeleted json:"deleted";
        pub create_time: Time8 => CreateTime json:"create_time";
        /// The create time, too.
        pub mtime: Time8 => MTime json:"modified";
        pub title: String => Title json:"title";
        pub is_dir: bool => IsDir json:"is_dir";

        pub content: Slice<Slice<Option<Rune>>> => Content json:"content";

        pub token_user: UUserID => TokenUser json:"tokenuser";
    }
}

pub async fn get_man_article_detail_wrapper(request: ApiRequest) -> Response {
    let (params, path) = Default::default();
    login_required_path_query(get_man_article_detail, params, path, request).await
}

pub async fn get_man_article_detail(
    _remote_addr: &str,
    user: &UserInfo,
    _params: &NoParams,
    path: &GetManArticleDetailPath,
    c: &Context,
) -> ApiResult<GetManArticleDetailResult> {
    let user_id = &user.user_id;
    let board_id = to_board_id(&path.fboard_id).await;
    let board_id = board_id.map_err(|e| Failure::new(board_id_err_to_status_code(&e), e))?;
    let farticle_id = without_leading_slash(&path.farticle_id);
    let article_id = farticle_id.to_man_article_id();

    // check board permission
    check_user_board_perm_readable(user, &board_id)
        .await
        .or_fail(403)?;

    // ensure that we do have the article.
    let article = try_get_man_article_content_info(user_id, &board_id, &article_id, c, false, true);
    let article = article.await.or_fail(500)?;
    let summary = article.article_detail_summary;

    Ok(GetManArticleDetailResult {
        bboard_id: path.fboard_id.clone(),
        article_id: farticle_id,
        level_idx: to_farticle_id_from_man_article_id(&summary.level_idx),
        is_deleted: summary.is_deleted,
        create_time: summary.create_time.to_time8(),
        mtime: summary.create_time.to_time8(),
        title: summary.title,
        is_dir: summary.is_dir,

        content: article.content,

        token_user: user_id.clone(),
    })
}

/// The value of `*aid` in a route starts with a slash. Panics on an empty id, as Go does.
pub(super) fn without_leading_slash(farticle_id: &FArticleID) -> FArticleID {
    match farticle_id.0.as_bytes()[0] {
        b'/' => FArticleID(farticle_id.0[1..].to_string()),
        _ => farticle_id.clone(),
    }
}
