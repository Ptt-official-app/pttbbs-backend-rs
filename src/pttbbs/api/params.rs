//! Routes, parameters and results of the go-pttbbs HTTP API. A Go type that is a pointer, such as
//! `type GetUserResult *bbs.Userec`, is an `Option` here.

use super::token::EmailTokenContext;
use crate::go_struct;
use crate::gocompat::{Bytes, Map, Slice};
use crate::pttbbs::bbs::{
    ArticleID, ArticleSummary, BBoardID, BoardDetail, BoardSummary, UUserID, Userec,
};
use crate::pttbbs::cmsys::Fnv64_t;
use crate::pttbbs::ptttype::{Bid, BrdAttr, ChessCode, CommentType, PERM, PERM2, SortIdx};
use crate::pttbbs::types::Time4;

pub const ATTEMPT_CHANGE_EMAIL_R: &str = "/user/:uid/attemptchangeemail";
pub const ATTEMPT_SET_ID_EMAIL_R: &str = "/user/:uid/attemptsetidemail";
pub const CHANGE_EMAIL_R: &str = "/user/:uid/changeemail";
pub const CHANGE_PASSWD_R: &str = "/user/:uid/changepasswd";
pub const CHECK_EXISTS_USER_R: &str = "/existsuser";
pub const CREATE_ARTICLE_R: &str = "/board/:bid/article";
pub const CREATE_BOARD_R: &str = "/class/:cls/board";
pub const CREATE_COMMENT_R: &str = "/board/:bid/article/:aid/comment";
pub const CROSS_POST_R: &str = "/board/:bid/article/:aid/crosspost";
pub const DELETE_ARTICLES_R: &str = "/board/:bid/deletearticles";
pub const EDIT_ARTICLE_R: &str = "/board/:bid/article/:aid/edit";
pub const GET_ARTICLE_R: &str = "/board/:bid/article/:aid";
pub const GET_EMAIL_TOKEN_INFO_R: &str = "/emailtoken/info";
pub const GET_FAV_R: &str = "/user/:uid/favorites";
pub const GET_USER_VISIT_COUNT_R: &str = "/uservisitcount";
pub const GET_VERSION_R: &str = "/version";
pub const LOAD_AUTO_COMPLETE_BOARDS_R: &str = "/boards/autocomplete";
pub const LOAD_BOARDS_BY_BIDS_R: &str = "/boards/bybids";
pub const LOAD_BOARD_SUMMARY_R: &str = "/board/:bid/summary";
pub const LOAD_BOTTOM_ARTICLES_R: &str = "/board/:bid/articles/bottom";
pub const LOAD_FULL_CLASS_BOARDS_R: &str = "/cls/boards";
pub const LOAD_GENERAL_ARTICLES_R: &str = "/board/:bid/articles";
pub const LOAD_GENERAL_BOARDS_BY_CLASS_R: &str = "/boards/byclass";
pub const LOAD_GENERAL_BOARDS_R: &str = "/boards";
pub const LOAD_GENERAL_BOARD_DETAILS_R: &str = "/boards/detail";
pub const LOAD_HOT_BOARDS_R: &str = "/boards/popular";
pub const LOGIN_R: &str = "/token";
pub const REGISTER_R: &str = "/register";
pub const SET_ID_EMAIL_R: &str = "/user/:uid/setidemail";
pub const WRITE_FAV_R: &str = "/user/:uid/favorites/post";

pub type CreateArticleResult = Option<ArticleSummary>;
pub type CreateBoardResult = Option<BoardSummary>;
pub type GetUserResult = Option<Userec>;
pub type LoadBoardSummaryResult = Option<BoardSummary>;

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct AttemptChangeEmailParams {
        pub client_info: String => ClientInfo json:"client_info";
        pub passwd: String => Passwd json:"password";
        pub email: String => Email json:"email";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct AttemptChangeEmailResult {
        pub user_id: UUserID => UserID json:"user_id";
        pub jwt: String => Jwt json:"email_token";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct AttemptSetIDEmailParams {
        pub client_info: String => ClientInfo json:"client_info";
        pub passwd: String => Passwd json:"password";
        pub email: String => Email json:"email";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct AttemptSetIDEmailResult {
        pub user_id: UUserID => UserID json:"user_id";
        pub jwt: String => Jwt json:"email_token";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct ChangeEmailParams {
        pub jwt: String => Jwt json:"email_token";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct ChangeEmailResult {
        pub user_id: UUserID => UserID json:"user_id";
        pub email: String => Email json:"email";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct ChangePasswdParams {
        pub client_info: String => ClientInfo json:"client_info";
        pub orig_passwd: String => OrigPasswd json:"orig_password";
        pub passwd: String => Passwd json:"password";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct ChangePasswdResult {
        pub user_id: UUserID => UserID json:"user_id";
        pub jwt: String => Jwt json:"access_token";
        pub token_type: String => TokenType json:"token_type";
        pub refresh: String => Refresh json:"refresh_token";
        pub access_expire: Time4 => AccessExpire json:"access_expire";
        pub refresh_expire: Time4 => RefreshExpire json:"refresh_expire";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct CheckExistsUserParams {
        pub username: String => Username json:"username";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct CheckExistsUserResult {
        pub user_id: UUserID => UserID json:"user_id";
        pub is_exists: bool => IsExists json:"is_exists";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct CreateArticleParams {
        pub post_type: Bytes => PostType json:"class" form:"class" url:"class";
        pub title: Bytes => Title json:"title" form:"title" url:"title";
        pub content: Slice<Bytes> => Content json:"content" form:"content" url:"content";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct CreateBoardParams {
        pub brdname: String => Brdname json:"brdname" form:"brdname" url:"brdname";
        pub brd_class: Bytes => BrdClass json:"class" form:"class" url:"class";
        pub brd_title: Bytes => BrdTitle json:"title" form:"title" url:"title";
        pub bms: Slice<UUserID> => BMs json:"bms" form:"bms" url:"bms";
        pub brd_attr: BrdAttr => BrdAttr json:"brdattr" form:"brdattr" url:"brdattr";
        pub level: PERM => Level json:"level,omitempty" form:"level,omitempty" url:"level,omitempty";
        pub chess_country: ChessCode => ChessCountry json:"chess_country,omitempty" form:"chess_country,omitempty" url:"chess_country,omitempty";
        pub is_group: bool => IsGroup json:"is_group" form:"is_group" url:"is_group";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct CreateCommentParams {
        pub comment_type: CommentType => CommentType json:"type" form:"type" url:"type";
        pub content: Bytes => Content json:"content" form:"content" url:"content";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct CreateCommentResult {
        pub content: Bytes => Content json:"content";
        pub mtime: Time4 => MTime json:"mtime";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct CrossPostParams {
        pub x_board_id: BBoardID => XBoardID json:"xbid" form:"xbid" url:"xbid";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct CrossPostResult {
        pub article_summary: Option<ArticleSummary> => ArticleSummary json:"article";
        pub comment: Bytes => Comment json:"comment";
        pub comment_mtime: Time4 => CommentMTime json:"comment_mtime";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct DeleteArticlesParams {
        pub article_ids: Slice<ArticleID> => ArticleIDs json:"aids" form:"aids" url:"aids" binding:"required";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct DeleteArticlesResult {
        pub article_ids: Slice<ArticleID> => ArticleIDs json:"aids";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct EditArticleParams {
        pub post_type: Bytes => PostType json:"class" form:"class" url:"class";
        pub title: Bytes => Title json:"title,omitempty" form:"title,omitempty" url:"title,omitempty";
        pub content: Slice<Bytes> => Content json:"content" form:"content" url:"content";
        pub old_sz: isize => OldSZ json:"oldsz" form:"oldsz" url:"oldsz";
        pub old_sum: Fnv64_t => OldSum json:"oldsum" form:"oldsum" url:"oldsum";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct EditArticleResult {
        pub mtime: Time4 => MTime json:"mtime";
        pub content: Bytes => Content json:"content";
        pub real_title: Bytes => RealTitle json:"title";
        pub class: Bytes => Class json:"class";
        pub full_title: Bytes => FullTitle json:"full_title";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct GetArticleParams {
        pub retrieve_ts: Time4 => RetrieveTS json:"last_ts,omitempty" form:"last_ts,omitempty" url:"last_ts,omitempty";
        pub is_system: bool => IsSystem json:"system,omitempty" form:"system,omitempty" url:"system,omitempty";
        pub is_hash: bool => IsHash json:"hash,omitempty" form:"hash,omitempty" url:"hash,omitempty";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct GetArticleResult {
        pub mtime: Time4 => MTime json:"mtime";
        pub content: Bytes => Content json:"content";
        pub hash: Fnv64_t => Hash json:"hash";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct GetEmailTokenInfoParams {
        pub jwt: String => Jwt json:"token" form:"token" url:"token";
        pub context: EmailTokenContext => Context json:"context" form:"context" url:"context";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct GetEmailTokenInfoResult {
        pub client_info: String => ClientInfo json:"client_info";
        pub user_id: UUserID => UserID json:"user_id";
        pub email: String => Email json:"email";
        pub expire: isize => Expire json:"expire";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct GetFavoritesParams {
        pub retrieve_ts: Time4 => RetrieveTS json:"last_ts,omitempty" form:"last_ts,omitempty" url:"last_ts,omitempty";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct GetFavoritesResult {
        pub mtime: Time4 => MTime json:"mtime";
        pub content: Bytes => Content json:"content";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct GetUserVisitCountResult {
        pub total: i32 => Total json:"total";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct GetVersionResult {
        pub version: String => Version json:"version";
        pub git_version: String => GitVersion json:"commit";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct IsBoardValidUserResult {
        pub is_valid: bool => IsValid json:"is_valid";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct IsBoardsValidUserParams {
        pub board_ids: Slice<BBoardID> => BoardIDs uri:"bids" binding:"required";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct IsBoardsValidUserResult {
        pub is_valid: Map<BBoardID, bool> => IsValid json:"is_valid";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadAutoCompleteBoardsParams {
        pub start_idx: String => StartIdx json:"start_idx,omitempty" form:"start_idx,omitempty" url:"start_idx,omitempty";
        pub n_boards: isize => NBoards json:"max,omitempty" form:"max,omitempty" url:"max,omitempty";
        pub keyword: String => Keyword json:"brdname,omitempty" form:"brdname,omitempty" url:"brdname,omitempty";
        pub asc: bool => Asc json:"asc,omitempty" form:"asc,omitempty" url:"asc,omitempty";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadBoardsByBidsParams {
        pub bids: Slice<Bid> => Bids json:"bids";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadBoardsByBidsResult {
        pub boards: Slice<Option<BoardSummary>> => Boards json:"data";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadBoardSummaryParams {}

    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadBottomArticlesResult {
        pub articles: Slice<Option<ArticleSummary>> => Articles json:"data";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadFullClassBoardsParams {
        pub start_bid: Bid => StartBid json:"start_bid,omitempty" form:"start_bid,omitempty" url:"start_bid,omitempty";
        pub n_boards: isize => NBoards json:"max" form:"max" url:"max";
        pub is_system: bool => IsSystem json:"system,omitempty" form:"system,omitempty" url:"system";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadFullClassBoardsResult {
        pub boards: Slice<Option<BoardSummary>> => Boards json:"data";
        pub next_bid: Bid => NextBid json:"next_bid";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadGeneralArticlesParams {
        pub start_idx: String => StartIdx json:"start_idx,omitempty" form:"start_idx,omitempty" url:"start_idx,omitempty";
        pub n_articles: isize => NArticles json:"max" form:"max" url:"max";
        pub desc: bool => Desc json:"desc,omitempty" form:"desc,omitempty" url:"desc";
        pub is_system: bool => IsSystem json:"system,omitempty" form:"system,omitempty" url:"system";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadGeneralArticlesResult {
        pub articles: Slice<Option<ArticleSummary>> => Articles json:"data";
        pub is_newest: bool => IsNewest json:"is_newest";
        pub next_idx: String => NextIdx json:"next_idx";
        pub next_create_time: Time4 => NextCreateTime json:"next_create_time";
        pub start_num_idx: SortIdx => StartNumIdx json:"start_num_idx";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadGeneralBoardDetailsParams {
        pub start_idx: String => StartIdx json:"start_idx,omitempty" form:"start_idx,omitempty" url:"start_idx,omitempty";
        pub n_boards: isize => NBoards json:"max" form:"max" url:"max";
        pub asc: bool => Asc json:"asc,omitempty" form:"asc,omitempty" url:"asc";
        pub is_system: bool => IsSystem json:"system,omitempty" form:"system,omitempty" url:"system";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadGeneralBoardDetailsResult {
        pub boards: Slice<Option<BoardDetail>> => Boards json:"data";
        pub next_idx: String => NextIdx json:"next_idx";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadGeneralBoardsParams {
        pub start_idx: String => StartIdx json:"start_idx,omitempty" form:"start_idx,omitempty" url:"start_idx,omitempty";
        pub n_boards: isize => NBoards json:"max" form:"max" url:"max";
        pub title: Bytes => Title json:"title,omitempty" form:"title,omitempty" url:"title,omitempty";
        pub keyword: Bytes => Keyword json:"keyword,omitempty" form:"keyword,omitempty" url:"keyword,omitempty";
        pub asc: bool => Asc json:"asc,omitempty" form:"asc,omitempty" url:"asc";
        pub is_system: bool => IsSystem json:"system,omitempty" form:"system,omitempty" url:"system";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadGeneralBoardsResult {
        pub boards: Slice<Option<BoardSummary>> => Boards json:"data";
        pub next_idx: String => NextIdx json:"next_idx";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct LoadHotBoardsResult {
        pub boards: Slice<Option<BoardSummary>> => Boards json:"data";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct LoginParams {
        pub client_info: String => ClientInfo json:"client_info";
        pub username: String => Username json:"username";
        pub passwd: String => Passwd json:"password";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct LoginResult {
        pub user_id: UUserID => UserID json:"user_id";
        pub jwt: String => Jwt json:"access_token";
        pub token_type: String => TokenType json:"token_type";
        pub refresh: String => Refresh json:"refresh_token";
        pub access_expire: Time4 => AccessExpire json:"access_expire";
        pub refresh_expire: Time4 => RefreshExpire json:"refresh_expire";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct RegisterParams {
        pub client_info: String => ClientInfo json:"client_info";
        pub username: String => Username json:"username";
        pub passwd: String => Passwd json:"password";
        pub email: String => Email json:"email,omitempty";
        pub nickname: Bytes => Nickname json:"nickname,omitempty";
        pub realname: Bytes => Realname json:"realname,omitempty";
        pub career: Bytes => Career json:"career,omitempty";
        pub address: Bytes => Address json:"address,omitempty";
        pub over18: bool => Over18 json:"over18";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct RegisterResult {
        pub user_id: UUserID => UserID json:"user_id";
        pub jwt: String => Jwt json:"access_token";
        pub token_type: String => TokenType json:"token_type";
        pub refresh: String => Refresh json:"refresh_token";
        pub access_expire: Time4 => AccessExpire json:"access_expire";
        pub refresh_expire: Time4 => RefreshExpire json:"refresh_expire";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct SetIDEmailParams {
        pub is_set: bool => IsSet json:"is_set";
        pub jwt: String => Jwt json:"email_token";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct SetIDEmailResult {
        pub user_id: UUserID => UserID json:"user_id";
        pub email: String => Email json:"email";
        pub user_level2: PERM2 => UserLevel2 json:"perm2";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct WriteFavoritesParams {
        pub content: Bytes => Content json:"content,omitempty" form:"content,omitempty" url:"content,omitempty";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct WriteFavoritesResult {
        pub mtime: Time4 => MTime json:"mtime";
    }
}
