use std::collections::{BTreeMap, HashMap};

use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, Failure, OrFail, OrFailWithStatus, UserInfo,
    board_id_err_to_status_code, check_user_board_perm_postable,
    deserialize_user_articles_and_update_db, login_required_path_json, set_user_read_article,
    simplify_content, to_board_id,
};
use crate::apitypes::{self, FBoardID};
use crate::dbcs::utf8_to_dbcs;
use crate::go_struct;
use crate::gocompat::Slice;
use crate::pttbbs::api as pttbbsapi;
use crate::pttbbs::bbs;
use crate::types::{Rune, now_nano_ts, utf8_to_big5};
use crate::utils::{backend_post, merge_url};

pub const CREATE_ARTICLE_R: &str = "/board/:bid/article";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct CreateArticleParams {
        pub post_type: String => PostType json:"class" form:"class" url:"class";
        pub title: String => Title json:"title" form:"title" url:"title";
        pub content: Slice<Slice<Option<Rune>>> => Content
            json:"content" form:"content" url:"content";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct CreateArticlePath {
        pub fboard_id: FBoardID => FBoardID uri:"bid" binding:"required";
    }
}

pub type CreateArticleResult = apitypes::ArticleSummary;

pub async fn create_article_wrapper(request: ApiRequest) -> Response {
    let (params, path) = Default::default();
    login_required_path_json(create_article, params, path, request).await
}

pub async fn create_article(
    _remote_addr: &str,
    user: &UserInfo,
    params: &CreateArticleParams,
    path: &CreateArticlePath,
    c: &Context,
) -> ApiResult<CreateArticleResult> {
    let user_id = &user.user_id;
    let board_id = to_board_id(&path.fboard_id).await;
    let board_id = board_id.map_err(|e| Failure::new(board_id_err_to_status_code(&e), e))?;
    check_user_board_perm_postable(user, &board_id)
        .await
        .or_fail(403)?;

    // backend
    let mut content = simplify_content(params.content.clone());
    let params_b = pttbbsapi::CreateArticleParams {
        post_type: utf8_to_big5(&params.post_type),
        title: utf8_to_big5(&params.title),
        content: utf8_to_dbcs(&mut content),
    };
    let url_map = HashMap::from([("bid", board_id.0.clone())]);
    let url = merge_url(&url_map, pttbbsapi::CREATE_ARTICLE_R);
    let result_b = backend_post(c.request(), &url, &params_b, BTreeMap::new()).await;
    let result_b: bbs::ArticleSummary = result_b.or_fail_with_status()?;

    // update to db
    let the_list_b = [Some(result_b)];
    let update_nano_ts = now_nano_ts();
    let articles = deserialize_user_articles_and_update_db(
        user_id,
        &board_id,
        &the_list_b,
        update_nano_ts,
        false,
    );
    let (article_summaries_db, _) = articles.await.or_fail(500)?;
    let article_summary_db = &article_summaries_db[0];

    let dummy_content = Slice::from(Vec::new());
    set_user_read_article(
        &dummy_content,
        user_id,
        &board_id,
        &article_summary_db.article_id,
        update_nano_ts,
    )
    .await;

    Ok(CreateArticleResult::from_with_regex(
        article_summary_db,
        user_id,
    ))
}
