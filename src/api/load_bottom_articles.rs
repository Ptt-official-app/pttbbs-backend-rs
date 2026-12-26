use axum::response::Response;

use super::{
    ApiRequest, ApiResult, ArticlePerms, Context, Failure, NoParams, OrFail, UserInfo,
    article_list, board_id_err_to_status_code, check_read_articles, check_user_board_perm_readable,
    login_required_path_query, to_board_id,
};
use crate::apitypes::{ArticleSummary, FBoardID};
use crate::go_struct;
use crate::gocompat::Slice;
use crate::pttbbs::bbs::UUserID;
use crate::schema::get_bottom_article_summaries;

pub const LOAD_BOTTOM_ARTICLES_R: &str = "/board/:bid/articles/bottom";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadBottomArticlesPath {
        pub fboard_id: FBoardID => FBoardID uri:"bid";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadBottomArticlesResult {
        pub list: Slice<Option<ArticleSummary>> => List json:"list";

        pub token_user: UUserID => TokenUser json:"tokenuser,omitempty";
    }
}

pub async fn load_bottom_articles_wrapper(request: ApiRequest) -> Response {
    let (params, path) = Default::default();
    login_required_path_query(load_bottom_articles, params, path, request).await
}

pub async fn load_bottom_articles(
    _remote_addr: &str,
    user: &UserInfo,
    _params: &NoParams,
    path: &LoadBottomArticlesPath,
    _c: &Context,
) -> ApiResult<LoadBottomArticlesResult> {
    let user_id = &user.user_id;
    let board_id = to_board_id(&path.fboard_id).await;
    let board_id = board_id.map_err(|e| Failure::new(board_id_err_to_status_code(&e), e))?;

    let user_board_perm = check_user_board_perm_readable(user, &board_id).await;
    let user_board_perm = user_board_perm.or_fail(403)?;

    let articles = get_bottom_article_summaries(&board_id).await.or_fail(500)?;

    let perms = ArticlePerms::check(user, &board_id, &articles, &user_board_perm).await;
    let perms = perms.or_fail(500)?;

    let read_articles = check_read_articles(user_id, &board_id, &articles).await;
    let read_articles = read_articles.or_fail(500)?;

    Ok(LoadBottomArticlesResult {
        list: article_list(&articles, &read_articles, &perms, &UUserID::default()),
        token_user: user_id.clone(),
    })
}
