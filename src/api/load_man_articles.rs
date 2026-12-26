use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, Failure, OrFail, UserInfo, board_id_err_to_status_code,
    check_user_board_perm_readable, login_required_path_query, to_board_id,
};
use crate::apitypes::{FArticleID, FBoardID, ManArticleSummary};
use crate::go_struct;
use crate::gocompat::Slice;
use crate::pttbbs::bbs::UUserID;
use crate::schema::get_man_article_summaries;

pub const LOAD_MAN_ARTICLES_R: &str = "/board/:bid/manuals";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadManArticlesParams {
        pub level_idx: FArticleID => LevelIdx
            json:"level_idx,omitempty" form:"level_idx,omitempty" url:"level_idx,omitempty";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadManArticlesPath {
        pub fboard_id: FBoardID => FBoardID uri:"bid";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadManArticlesResult {
        pub list: Slice<Option<ManArticleSummary>> => List json:"list";

        pub token_user: UUserID => TokenUser json:"tokenuser,omitempty";
    }
}

pub async fn load_man_articles_wrapper(request: ApiRequest) -> Response {
    let (params, path) = Default::default();
    login_required_path_query(load_man_articles, params, path, request).await
}

pub async fn load_man_articles(
    _remote_addr: &str,
    user: &UserInfo,
    params: &LoadManArticlesParams,
    path: &LoadManArticlesPath,
    _c: &Context,
) -> ApiResult<LoadManArticlesResult> {
    let board_id = to_board_id(&path.fboard_id).await;
    let board_id = board_id.map_err(|e| Failure::new(board_id_err_to_status_code(&e), e))?;

    // check board permission
    check_user_board_perm_readable(user, &board_id)
        .await
        .or_fail(403)?;

    let level = params.level_idx.to_man_article_id();
    let articles = get_man_article_summaries(&board_id, &level).await;
    let articles = articles.or_fail(500)?;

    let nobody = UUserID::default();
    let list = articles.iter();
    Ok(LoadManArticlesResult {
        list: list
            .map(|each| Some(ManArticleSummary::new(each, &nobody)))
            .collect(),
        token_user: user.user_id.clone(),
    })
}
