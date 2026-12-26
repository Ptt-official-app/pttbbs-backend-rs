use axum::response::Response;

use super::{
    ApiRequest, ApiResult, Context, Failure, OrFail, UserInfo, board_id_err_to_status_code,
    check_user_article_perm_readable, is_board_valid_user, login_required_path_query, to_board_id,
    try_get_article_content_info,
};
use crate::apitypes::{FArticleID, FBoardID, to_farticle_id, to_fboard_id, to_ftitle, to_url};
use crate::go_struct;
use crate::gocompat::{GoString, Slice};
use crate::pttbbs::bbs::UUserID;
use crate::pttbbs::ptttype::{FileMode, SubjectType};
use crate::schema::get_user_name_info;
use crate::types::{Rune, Time8};

pub const GET_ARTICLE_R: &str = "/board/:bid/article/:aid";

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct GetArticleDetailParams {}

    #[derive(Debug, Clone, PartialEq)]
    pub struct GetArticleDetailPath {
        pub fboard_id: FBoardID => FBoardID uri:"bid";
        pub farticle_id: FArticleID => FArticleID uri:"aid";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct GetArticleDetailResult {
        pub bboard_id: FBoardID => BBoardID json:"bid";
        pub article_id: FArticleID => ArticleID json:"aid";
        pub is_deleted: bool => IsDeleted json:"deleted";
        pub create_time: Time8 => CreateTime json:"create_time";
        pub mtime: Time8 => MTime json:"modified";
        pub recommend: isize => Recommend json:"recommend";
        pub n_comments: isize => NComments json:"n_comments";
        pub owner: UUserID => Owner json:"owner";
        pub nickname: String => Nickname json:"nickname";
        pub title: String => Title json:"title";
        pub money: isize => Money json:"money";
        /// can be: R: 轉, \[class\]
        pub class: String => Class json:"class";
        pub filemode: FileMode => Filemode json:"mode";

        pub subject_type: SubjectType => SubjectType json:"subject_type";

        pub url: String => URL json:"url";
        pub read: bool => Read json:"read";

        pub brdname: String => Brdname json:"brdname";

        pub content: Slice<Slice<Option<Rune>>> => Content json:"content";
        pub content_prefix: Slice<Slice<Option<Rune>>> => ContentPrefix json:"prefix";

        pub ip: GoString => IP json:"ip";
        /// ip 的中文呈現, 外國則為國家.
        pub host: GoString => Host json:"host";
        pub bbs: GoString => BBS json:"bbs";

        /// 評價
        pub rank: isize => Rank json:"rank";

        pub token_user: UUserID => TokenUser json:"tokenuser";
    }
}

pub async fn get_article_detail_wrapper(request: ApiRequest) -> Response {
    let (params, path) = Default::default();
    login_required_path_query(get_article_detail, params, path, request).await
}

pub async fn get_article_detail(
    _remote_addr: &str,
    user: &UserInfo,
    _params: &GetArticleDetailParams,
    path: &GetArticleDetailPath,
    c: &Context,
) -> ApiResult<GetArticleDetailResult> {
    let user_id = &user.user_id;
    let board_id = to_board_id(&path.fboard_id).await;
    let board_id = board_id.map_err(|e| Failure::new(board_id_err_to_status_code(&e), e))?;
    let article_id = path.farticle_id.to_article_id();

    // check permission
    let readable = check_user_article_perm_readable(user, &board_id, &article_id, true).await;
    readable.or_fail(403)?;

    // validate user
    is_board_valid_user(&board_id, user_id)?;

    // ensure that we do have the article.
    let article =
        try_get_article_content_info(user_id, &board_id, &article_id, c, false, false, true);
    let article = article.await?;
    let summary = article.article_detail_summary;

    // The status code stays that of the article.
    let user_name_info = get_user_name_info(&summary.owner).await.or_fail(200)?;

    Ok(GetArticleDetailResult {
        bboard_id: to_fboard_id(&summary.bboard_id),
        article_id: to_farticle_id(&summary.article_id),
        is_deleted: false,
        create_time: summary.create_time.to_time8(),
        mtime: summary.mtime.to_time8(),
        recommend: summary.recommend,
        n_comments: summary.n_comments,
        owner: summary.owner,
        nickname: user_name_info.unwrap_or_default().nickname,
        title: to_ftitle(&summary.title),
        money: summary.money,
        class: summary.class,
        filemode: summary.filemode,
        url: to_url(&path.fboard_id, &path.farticle_id),
        read: true,
        brdname: board_id.to_brdname(),
        content: article.info.content,
        content_prefix: article.info.content_prefix,
        ip: article.info.ip,
        host: article.info.host,
        bbs: article.info.bbs,
        rank: summary.rank,
        subject_type: summary.subject_type,

        token_user: user_id.clone(),
    })
}
