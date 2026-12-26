use std::collections::{BTreeMap, HashMap};

use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, Failure, OrFail, OrFailWithStatus, UserInfo,
    board_id_err_to_status_code, check_user_articles_perm_deletable,
    check_user_board_perm_readable, login_required_path_json, to_board_id,
};
use crate::apitypes::{FArticleID, FBoardID};
use crate::go_struct;
use crate::gocompat::Slice;
use crate::pttbbs::api as pttbbsapi;
use crate::pttbbs::bbs::UUserID;
use crate::schema;
use crate::types::now_nano_ts;
use crate::utils::{backend_post, merge_url};

pub const DELETE_ARTICLES_R: &str = "/board/:bid/deletearticles";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct DeleteArticlesParams {
        pub article_ids: Slice<FArticleID> => ArticleIDs
            json:"aids" form:"aids" url:"aids" binding:"required";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct DeleteArticlesPath {
        pub fboard_id: FBoardID => FBoardID uri:"bid";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct DeleteArticlesResult {
        pub success: bool => Success json:"success";
        pub token_user: UUserID => TokenUser json:"tokenuser";
    }
}

pub async fn delete_articles_wrapper(request: ApiRequest) -> Response {
    let (params, path) = Default::default();
    login_required_path_json(delete_articles, params, path, request).await
}

/// Also deletes the comments and the ranks of the articles. Articles that the user may not delete
/// are left out.
pub async fn delete_articles(
    _remote_addr: &str,
    user: &UserInfo,
    params: &DeleteArticlesParams,
    path: &DeleteArticlesPath,
    c: &Context,
) -> ApiResult<DeleteArticlesResult> {
    let board_id = to_board_id(&path.fboard_id).await;
    let board_id = board_id.map_err(|e| Failure::new(board_id_err_to_status_code(&e), e))?;
    let user_board_perm = check_user_board_perm_readable(user, &board_id).await;
    let user_board_perm = user_board_perm.or_fail(403)?;

    let article_ids = params.article_ids.iter();
    let article_ids: Slice<_> = article_ids.map(FArticleID::to_article_id).collect();
    let article_perm_map =
        check_user_articles_perm_deletable(user, &board_id, &article_ids, Some(&user_board_perm));
    let article_perm_map = article_perm_map.await.or_fail(500)?;
    let deletable = article_perm_map
        .into_iter()
        .filter(|(_, perm)| perm.is_ok());

    // to go-pttbbs
    let params_b = pttbbsapi::DeleteArticlesParams {
        article_ids: deletable.map(|(article_id, _)| article_id).collect(),
    };
    let url_map = HashMap::from([("bid", board_id.0.clone())]);
    let url = merge_url(&url_map, pttbbsapi::DELETE_ARTICLES_R);
    let result_b = backend_post(c.request(), &url, &params_b, BTreeMap::new()).await;
    let result_b: pttbbsapi::DeleteArticlesResult = result_b.or_fail_with_status()?;

    // update to db
    // TODO backend response success deleted articles, if any failed, we should not delete failed one.
    let article_ids = &result_b.article_ids;
    let update_nano_ts = now_nano_ts();
    schema::delete_articles(&board_id, article_ids, update_nano_ts)
        .await
        .or_fail(500)?;
    schema::delete_comments_by_articles(&board_id, article_ids, update_nano_ts)
        .await
        .or_fail(500)?;
    schema::delete_ranks(&board_id, article_ids, update_nano_ts)
        .await
        .or_fail(500)?;
    Ok(DeleteArticlesResult {
        success: true,
        token_user: user.user_id.clone(),
    })
}
