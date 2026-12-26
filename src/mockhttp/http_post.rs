use std::any::{Any, type_name};

use super::*;
use crate::gocompat::error::Result;
use crate::pttbbs::api::{
    CHECK_EXISTS_USER_R, GET_USER_VISIT_COUNT_R, GetFavoritesResult, LOAD_AUTO_COMPLETE_BOARDS_R,
    LOAD_BOARDS_BY_BIDS_R, LOAD_FULL_CLASS_BOARDS_R, LOAD_GENERAL_BOARD_DETAILS_R,
    LOAD_GENERAL_BOARDS_BY_CLASS_R, LOAD_GENERAL_BOARDS_R, LOAD_HOT_BOARDS_R, LOGIN_R, REGISTER_R,
};

/// Answers a request with the data of Go's `mockhttp`. `result` is an `Option` of the result type.
/// Panics when the caller uses other types than Go.
pub fn http_post(url: &str, data: &dyn Any, result: &mut dyn Any) -> (isize, Result<()>) {
    match url {
        LOGIN_R => parse_result(Some(login(params(data))), result),
        REGISTER_R => parse_result(Some(register(params(data))), result),
        LOAD_GENERAL_BOARDS_R => {
            parse_result(Some(load_general_boards(Some(params(data)))), result)
        }
        LOAD_GENERAL_BOARD_DETAILS_R => {
            parse_result(Some(load_general_board_details(Some(params(data)))), result)
        }
        LOAD_AUTO_COMPLETE_BOARDS_R => {
            parse_result(Some(load_auto_complete_boards(params(data))), result)
        }
        LOAD_GENERAL_BOARDS_BY_CLASS_R => {
            parse_result(Some(load_general_boards_by_class(params(data))), result)
        }
        LOAD_HOT_BOARDS_R => parse_result(Some(load_hot_boards()), result),
        "/board/10_WhoAmI/article/1VtWRel9" | "/board/WhoAmI/article/1VtWRel9" => {
            parse_result(Some(get_article_detail(params(data))), result)
        }
        "/board/10_WhoAmI/article/1VrooM21" | "/board/WhoAmI/article/1VrooM21" => {
            parse_result(Some(get_article_detail2(params(data))), result)
        }
        "/board/10_WhoAmI/article/1VrooM21/edit" => {
            parse_result(Some(edit_article_detail2(params(data))), result)
        }
        "/board/10_WhoAmI/article/1VrooM22" => {
            parse_result(Some(get_article_detail2(params(data))), result)
        }
        "/board/10_WhoAmI/article/1VrooM22/edit" => {
            parse_result(Some(edit_article_detail2(params(data))), result)
        }
        "/board/10_WhoAmI/article/1VrooM22/comment" => {
            parse_result(Some(create_comment(params(data))), result)
        }
        "/board/10_WhoAmI/article/1Vo_N0CD" | "/board/WhoAmI/article/1Vo_N0CD" => {
            parse_result(Some(get_article_detail4(params(data))), result)
        }
        "/board/10_WhoAmI/article" => parse_result(Some(create_article(params(data))), result),
        "/board/10_WhoAmI/articles" => {
            parse_result(Some(load_general_articles2(params(data))), result)
        }
        "/board/1_SYSOP/article" => parse_result(Some(create_article2(params(data))), result),
        "/board/1_SYSOP/article/1VrooM21" => {
            parse_result(Some(get_article_detail3(params(data))), result)
        }
        "/board/1_SYSOP/article/1VrooM21/edit" => {
            parse_result(Some(edit_article_detail3(params(data))), result)
        }
        "/board/1_SYSOP/article/1VrooM21/comment" => {
            parse_result(Some(create_comment2(params(data))), result)
        }
        "/board/1_SYSOP/article/1VrooM23" => {
            parse_result(Some(get_article_detail3(params(data))), result)
        }
        "/board/1_SYSOP/article/1VrooM23/edit" => {
            parse_result(Some(edit_article_detail3(params(data))), result)
        }
        "/board/1_SYSOP/article/1VrooM23/comment" => {
            parse_result(Some(create_comment2(params(data))), result)
        }
        "/board/1_SYSOP/articles" => {
            parse_result(Some(load_general_articles3(params(data))), result)
        }
        "/board/1_SYSOP/article/1VtWRel9/crosspost" => {
            parse_result(Some(cross_post(params(data))), result)
        }
        "/board/10_WhoAmI/deletearticles" => {
            parse_result(Some(delete_articles(params(data))), result)
        }
        "/board/10_WhoAmI/articles/bottom" => {
            parse_result(Some(load_bottom_articles(None)), result)
        }
        "/user/SYSOP/information" => parse_result(Some(get_user()), result),
        "/user/SYSOP/changepasswd" => parse_result(Some(change_passwd(params(data))), result),
        "/user/SYSOP/attemptchangeemail" => {
            parse_result(Some(attempt_change_email(params(data))), result)
        }
        "/user/SYSOP/changeemail" => parse_result(Some(change_email(params(data))), result),
        "/user/SYSOP/attemptsetidemail" => {
            parse_result(Some(attempt_set_id_email(params(data))), result)
        }
        "/user/SYSOP/setidemail" => parse_result(Some(set_id_email(params(data))), result),
        "/emailtoken/info" => parse_result(Some(get_email_token_info(params(data))), result),
        "/user/SYSOP/favorites" => parse_result(Some(get_favorites(params(data))), result),
        "/user/NoFavUser/favorites" => parse_result(Some(GetFavoritesResult::default()), result),
        "/user/SYSOP/favorites/post" => parse_result(Some(write_favorites(params(data))), result),
        LOAD_BOARDS_BY_BIDS_R => parse_result(Some(load_boards_by_bids(params(data))), result),
        CHECK_EXISTS_USER_R => parse_result(check_exists_user(params(data)), result),
        "/board/10_WhoAmI/isvalid" => parse_result(Some(is_board_valid_user()), result),
        "/board/1_test1/isvalid" => parse_result(Some(is_board_valid_user()), result),
        "/board/1_test1/summary" => parse_result(Some(get_board_summary(params(data))), result),
        "/class/2/board" => parse_result(Some(create_board(params(data))), result),
        "/board/2_test2/isvalid" => parse_result(Some(is_board_valid_user()), result),
        "/board/3_3........../isvalid" => parse_result(Some(is_board_valid_user()), result),
        "/board/10_WhoAmI/article/1VrooM21/comment" => {
            parse_result(Some(create_comment(params(data))), result)
        }
        "/boards/isvalid" => parse_result(Some(is_boards_valid_user(params(data))), result),
        LOAD_FULL_CLASS_BOARDS_R => {
            parse_result(Some(load_full_class_boards(params(data))), result)
        }
        GET_USER_VISIT_COUNT_R => parse_result(Some(get_user_visit_count()), result),
        _ => (500, Err(ERR_URL)),
    }
}

fn params<T: 'static>(data: &dyn Any) -> &T {
    let params = data.downcast_ref();
    params.unwrap_or_else(|| panic!("the params are not {}", type_name::<T>()))
}

pub(super) fn parse_result<T: 'static>(
    backend_result: Option<T>,
    http_result: &mut dyn Any,
) -> (isize, Result<()>) {
    let http_result = http_result.downcast_mut::<Option<T>>();
    let http_result =
        http_result.unwrap_or_else(|| panic!("the result is not {}", type_name::<T>()));
    *http_result = backend_result;
    (200, Ok(()))
}
