use crate::pttbbs::api::{CheckExistsUserParams, CheckExistsUserResult};

pub fn check_exists_user(params: &CheckExistsUserParams) -> Option<CheckExistsUserResult> {
    let is_exists = match params.username.as_str() {
        "SYSOP2" => false,
        "SYSOP" => true,
        _ => return None,
    };
    Some(CheckExistsUserResult {
        user_id: params.username.clone().into(),
        is_exists,
    })
}
