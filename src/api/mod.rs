//! The HTTP API. Every handler is a function like in Go, and its `*_wrapper` takes the request.

pub mod add_favorite_board;
pub mod add_favorite_folder;
pub mod add_favorite_line;
#[allow(clippy::module_inception)] // The Go file name.
pub mod api;
pub mod api_login_required;
pub mod api_login_required_path;
pub mod api_login_required_redirect_path;
pub mod api_path;
pub mod api_redirect;
pub mod api_result;
pub mod api_utils;
pub mod article_utils;
pub mod attempt_change_email;
pub mod attempt_login;
pub mod attempt_register_user;
pub mod attempt_set_id_email;
pub mod auth_rate_limit;
mod binding;
pub mod board_utils;
pub mod board_utils_load_pttweb_boards;
pub mod brdname_lists;
pub mod change_email;
pub mod change_passwd;
pub mod check_exists_user;
pub mod client_utils;
pub mod comment_utils;
pub mod consts;
pub mod context;
pub mod create_article;
pub mod create_board;
pub mod create_comment;
pub mod create_rank;
pub mod cross_post;
pub mod delete_articles;
pub mod delete_comments;
pub mod delete_favorite;
pub mod edit_article;
pub mod errors;
pub mod get_article_blocks;
pub mod get_article_blocks_all_guest;
pub mod get_article_detail;
pub mod get_article_detail_all_guest;
pub mod get_board_detail;
pub mod get_board_detail_all_guest;
pub mod get_board_summary;
pub mod get_board_summary_all_guest;
pub mod get_man_article_blocks;
pub mod get_man_article_detail;
pub mod get_my_user_info;
pub mod get_user_id;
pub mod get_user_id_all_guest;
pub mod get_user_info;
pub mod get_user_visit_count;
pub mod get_username;
pub mod get_version;
pub mod html;
pub mod index;
pub mod jwt;
pub mod limit;
pub mod load_article_comments;
pub mod load_article_comments_all_guest;
pub mod load_auto_complete_boards;
pub mod load_bottom_articles;
pub mod load_bottom_articles_guest;
pub mod load_class_boards;
pub mod load_favorite_boards;
pub mod load_general_articles;
pub mod load_general_articles_all_guest;
pub mod load_general_articles_by_keyword;
pub mod load_general_boards;
pub mod load_general_boards_by_class;
pub mod load_man_articles;
pub mod load_popular_articles;
pub mod load_popular_boards;
pub mod load_popular_boards_all_guest;
pub mod load_user_articles;
pub mod load_user_comments;
mod lock;
pub mod login;
pub mod login_register_utils;
pub mod logout;
pub mod man_article_utils;
pub mod options;
pub mod refresh;
pub mod refresh_board_id_white_list_map_all_guest;
pub mod refresh_brdname_black_list_map_all_guest;
pub mod register_client;
pub mod register_user;
pub mod reply_comments;
pub mod set_id_email;
pub mod types;
pub mod user_article_perm;
pub mod user_board_perm;
pub mod user_favorites_utils;
pub mod user_perm_info;
pub mod user_utils;
pub mod validate_remote_addr;
pub mod zk;

#[cfg(test)]
mod add_favorite_board_test;
#[cfg(test)]
mod add_favorite_folder_test;
#[cfg(test)]
mod add_favorite_line_test;
#[cfg(test)]
mod all_guest_routes_test;
#[cfg(test)]
mod api_login_user_test;
#[cfg(test)]
mod api_result_test;
#[cfg(test)]
mod api_utils_test;
#[cfg(test)]
mod article_lists_test;
#[cfg(test)]
mod article_utils_read_test;
#[cfg(test)]
mod article_utils_test;
#[cfg(test)]
mod articles_testinit;
#[cfg(test)]
mod attempt_change_email_test;
#[cfg(test)]
mod attempt_register_user_test;
#[cfg(test)]
mod attempt_set_id_email_test;
#[cfg(test)]
mod auth_rate_limit_test;
#[cfg(test)]
mod board_id_status_code_test;
#[cfg(test)]
mod board_utils_load_pttweb_boards_test;
#[cfg(test)]
mod board_utils_load_pttweb_popular_test;
#[cfg(test)]
mod board_utils_test;
#[cfg(test)]
mod brdname_lists_test;
#[cfg(test)]
mod change_email_test;
#[cfg(test)]
mod change_passwd_test;
#[cfg(test)]
mod check_exists_user_test;
#[cfg(test)]
mod create_article_test;
#[cfg(test)]
mod create_board_test;
#[cfg(test)]
mod create_comment_test;
#[cfg(test)]
mod create_rank_test;
#[cfg(test)]
mod cross_post_test;
#[cfg(test)]
mod delete_articles_test;
#[cfg(test)]
mod delete_comments_test;
#[cfg(test)]
mod delete_favorite_test;
#[cfg(test)]
mod edit_article_test;
#[cfg(test)]
mod get_article_blocks_test;
#[cfg(test)]
mod get_article_detail_test;
#[cfg(test)]
mod get_board_detail_test;
#[cfg(test)]
mod get_board_summary_test;
#[cfg(test)]
mod get_man_article_blocks_test;
#[cfg(test)]
mod get_man_article_detail_test;
#[cfg(test)]
mod get_my_user_info_test;
#[cfg(test)]
mod get_user_id_test;
#[cfg(test)]
mod get_user_info_test;
#[cfg(test)]
mod get_user_visit_count_test;
#[cfg(test)]
mod get_version_test;
#[cfg(test)]
mod go_accounts_test;
#[cfg(test)]
mod go_articles_test;
#[cfg(test)]
mod go_boards_test;
#[cfg(test)]
mod go_lines_test;
#[cfg(test)]
mod go_perm_test;
#[cfg(test)]
mod go_utils_test;
#[cfg(test)]
mod go_wrappers_test;
#[cfg(test)]
mod go_writes_bindings_test;
#[cfg(test)]
mod go_writes_test;
#[cfg(test)]
mod html_test;
#[cfg(test)]
mod index_test;
#[cfg(test)]
mod limit_test;
#[cfg(test)]
mod load_article_comments_test;
#[cfg(test)]
mod load_auto_complete_boards_test;
#[cfg(test)]
mod load_bottom_articles_test;
#[cfg(test)]
mod load_class_boards_test;
#[cfg(test)]
mod load_favorite_boards_test;
#[cfg(test)]
mod load_general_articles_by_keyword_test;
#[cfg(test)]
mod load_general_articles_test;
#[cfg(test)]
mod load_general_boards_by_class_test;
#[cfg(test)]
mod load_general_boards_test;
#[cfg(test)]
mod load_man_articles_test;
#[cfg(test)]
mod load_popular_boards_test;
#[cfg(test)]
mod load_user_articles_test;
#[cfg(test)]
mod load_user_comments_test;
#[cfg(test)]
mod lock_test;
#[cfg(test)]
mod login_register_utils_test;
#[cfg(test)]
mod login_test;
#[cfg(test)]
mod logout_test;
#[cfg(test)]
mod man_article_utils_test;
#[cfg(test)]
mod ptt_web_test;
#[cfg(test)]
mod refresh_brdname_list_map_test;
#[cfg(test)]
mod refresh_test;
#[cfg(test)]
mod register_client_test;
#[cfg(test)]
mod register_user_test;
#[cfg(test)]
mod reply_comments_test;
#[cfg(test)]
mod send_test;
#[cfg(test)]
mod set_id_email_test;
#[cfg(test)]
mod status_code_test;
#[cfg(test)]
pub mod testinit;
#[cfg(test)]
mod user_article_perm_test;
#[cfg(test)]
mod user_board_perm_test;
#[cfg(test)]
mod user_favorites_utils_test;
#[cfg(test)]
mod user_utils_test;
#[cfg(test)]
mod zk_test;

pub use api::*;
pub use api_login_required::*;
pub use api_login_required_path::*;
pub use api_login_required_redirect_path::*;
pub use api_path::*;
pub use api_redirect::*;
pub use api_result::*;
pub use api_utils::*;
pub use article_utils::*;
pub use auth_rate_limit::*;
pub use board_utils::*;
pub use board_utils_load_pttweb_boards::*;
pub use brdname_lists::*;
pub use client_utils::*;
pub use comment_utils::*;
pub use consts::*;
pub use context::*;
pub use errors::*;
pub use get_version::*;
pub use index::*;
pub use jwt::*;
pub use limit::*;
pub use lock::*;
pub use login_register_utils::*;
pub use man_article_utils::*;
pub use options::*;
pub use types::*;
pub use user_article_perm::*;
pub use user_board_perm::*;
pub use user_favorites_utils::*;
pub use user_perm_info::*;
pub use user_utils::*;
pub use validate_remote_addr::*;
pub use zk::*;
#[allow(unused_imports, reason = "some handlers are not ported yet")]
pub use {
    add_favorite_board::*, add_favorite_folder::*, add_favorite_line::*, attempt_change_email::*,
    attempt_login::*, attempt_register_user::*, attempt_set_id_email::*, change_email::*,
    change_passwd::*, check_exists_user::*, create_article::*, create_board::*, create_comment::*,
    create_rank::*, cross_post::*, delete_articles::*, delete_comments::*, delete_favorite::*,
    edit_article::*, get_article_blocks::*, get_article_blocks_all_guest::*, get_article_detail::*,
    get_article_detail_all_guest::*, get_board_detail::*, get_board_detail_all_guest::*,
    get_board_summary::*, get_board_summary_all_guest::*, get_man_article_blocks::*,
    get_man_article_detail::*, get_my_user_info::*, get_user_id::*, get_user_id_all_guest::*,
    get_user_info::*, get_user_visit_count::*, get_username::*, html::*, load_article_comments::*,
    load_article_comments_all_guest::*, load_auto_complete_boards::*, load_bottom_articles::*,
    load_bottom_articles_guest::*, load_class_boards::*, load_favorite_boards::*,
    load_general_articles::*, load_general_articles_all_guest::*,
    load_general_articles_by_keyword::*, load_general_boards::*, load_general_boards_by_class::*,
    load_man_articles::*, load_popular_articles::*, load_popular_boards::*,
    load_popular_boards_all_guest::*, load_user_articles::*, load_user_comments::*, login::*,
    logout::*, refresh::*, refresh_board_id_white_list_map_all_guest::*,
    refresh_brdname_black_list_map_all_guest::*, register_client::*, register_user::*,
    reply_comments::*, set_id_email::*,
};
