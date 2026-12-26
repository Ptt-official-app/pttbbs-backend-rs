//! The futures of the handlers have to be `Send`, or axum does not take them. A function that is
//! not fails here instead of in the first handler that calls it.

use super::board_utils_load_pttweb_boards::load_ptt_web_boards_get_is_over18;
use super::*;

/// Calls nothing: only the type of the future counts.
fn assert_send<F: Future + Send>(_function: impl FnOnce() -> F) {}

fn any<T>() -> T {
    unreachable!("the functions are not called")
}

#[test]
fn a_handler_may_call_every_shared_function() {
    assert_send(|| verify_jwt(any()));
    assert_send(|| get_login_user(any()));
    assert_send(|| process_csrf_content(any(), any(), any()));
    assert_send(|| update_article_content_info(any(), any(), any(), any()));
    assert_send(|| deserialize_articles_and_update_db(any(), any(), any()));
    assert_send(|| deserialize_user_articles_and_update_db(any(), any(), any(), any(), any()));
    assert_send(|| deserialize_pb_articles_and_update_db(any(), any(), any(), any()));
    assert_send(|| try_get_article_content_info(any(), any(), any(), any(), any(), any(), any()));
    assert_send(|| set_user_read_article(any(), any(), any(), any(), any()));
    assert_send(|| edit_article_get_article_content_info(any(), any(), any(), any(), any()));
    assert_send(|| auth_rate_limit_by_ip(any(), any()));
    assert_send(|| to_board_id(any()));
    assert_send(|| to_readable_board_id(any(), any()));
    assert_send(|| bid_to_board_id(any()));
    assert_send(|| deserialize_boards_and_update_db(any(), any()));
    assert_send(|| deserialize_user_boards_and_update_db(any(), any(), any()));
    assert_send(|| deserialize_pb_boards_and_update_db(any(), any()));
    assert_send(|| deserialize_user_pb_boards_and_update_db(any(), any()));
    assert_send(|| deserialize_board_details_and_update_db(any(), any()));
    assert_send(|| get_board_summary_map_from_bids(any(), any(), any()));
    assert_send(|| check_user_read_board(any(), any(), any()));
    assert_send(|| try_load_ptt_web_popular_boards(any()));
    assert_send(|| load_ptt_web_boards_get_is_over18(any(), any()));
    assert_send(|| check_client(any(), any()));
    assert_send(|| try_update_first_comments(any(), any(), any(), any()));
    assert_send(|| try_update_comments(any(), any()));
    assert_send(|| post_update_comments(any(), any(), any(), any()));
    assert_send(|| edit_article_compile_content(any(), any(), any(), any(), any()));
    assert_send(|| gen_2fa_token_and_send_email(any(), any(), any(), any(), any(), any()));
    assert_send(|| check_2fa_token(any(), any()));
    assert_send(|| gen_email_verification_token_and_send_email(any(), any(), any(), any()));
    assert_send(|| get_email_from_email_verification_token(any()));
    assert_send(|| gen_user_id(any()));
    assert_send(|| gen_username(any()));
    assert_send(|| gen_access_and_refresh_tokens(any(), any(), any()));
    assert_send(|| verify_access_token(any()));
    assert_send(|| revoke_access_token(any()));
    assert_send(|| revoke_refresh_token(any()));
    assert_send(|| login_input_to_username_email(any()));
    assert_send(|| login_get_email_by_username(any()));
    assert_send(|| login_get_username_by_email(any()));
    assert_send(|| update_man_article_content_info(any(), any(), any(), any(), any()));
    assert_send(|| deserialize_pb_man_articles_and_update_db(any(), any(), any(), any()));
    assert_send(|| try_get_man_article_content_info(any(), any(), any(), any(), any(), any()));
    assert_send(|| check_user_article_perm_readable(any(), any(), any(), any()));
    assert_send(|| check_user_article_perm_editable(any(), any(), any(), any()));
    assert_send(|| check_user_articles_perm_editable(any(), any(), any(), any()));
    assert_send(|| check_user_article_perm_deletable(any(), any(), any()));
    assert_send(|| check_user_articles_perm_deletable(any(), any(), any(), any()));
    assert_send(|| check_user_articles_perm_editable_deletable(any(), any(), any(), any()));
    assert_send(|| check_user_board_perm_creatable(any()));
    assert_send(|| check_user_board_perm_readable(any(), any()));
    assert_send(|| check_user_board_perm_readable_core(any(), any(), any(), any()));
    assert_send(|| check_user_board_perm_postable(any(), any()));
    assert_send(|| check_user_board_perm_postable_core(any(), any(), any(), any(), any(), any()));
    assert_send(|| check_user_board_perm_editable(any(), any()));
    assert_send(|| check_board_bm(any(), any(), any()));
    assert_send(|| check_cooldown(any(), any(), any()));
    assert_send(|| try_get_user_favorites(any(), any(), any(), any(), any(), any()));
    assert_send(|| try_get_user_favorites_core(any(), any()));
    assert_send(|| try_get_all_user_favorites(any(), any()));
    assert_send(|| get_all_user_favorites_from_db(any()));
    assert_send(|| try_get_board_summary_map_from_user_favorites(any(), any(), any()));
    assert_send(|| try_write_fav(any(), any(), any()));
    assert_send(|| check_user_fav_board(any(), any(), any(), any()));
    assert_send(|| post_add_favorite(any(), any(), any(), any(), any(), any()));
    assert_send(|| get_user_perm_info(any()));
    assert_send(|| deserialize_user_detail_and_update_db_guest(any()));
    assert_send(|| serialize_email_token_and_email(any(), any(), any(), any(), any(), any()));
    assert_send(|| check_unique_id_email(any()));
    assert_send(|| check_unique_email(any()));
    assert_send(|| get_email_token_info(any(), any(), any()));
    assert_send(|| ArticleLock::take(any()));
    assert_send(|| any::<ArticleLock>().hold_during(std::future::ready(())));
}
