use crate::pttbbs::api::{ChangeEmailParams, ChangeEmailResult};
use crate::pttbbs::bbs::UUserID;

pub fn change_email(_params: &ChangeEmailParams) -> ChangeEmailResult {
    ChangeEmailResult {
        user_id: UUserID::from("SYSOP"),
        email: "test@ptt.test".into(),
    }
}
