use super::login::create_token;
use crate::pttbbs::api::{ChangePasswdParams, ChangePasswdResult};

pub fn change_passwd(_params: &ChangePasswdParams) -> ChangePasswdResult {
    ChangePasswdResult {
        user_id: "SYSOP".into(),
        jwt: create_token(),
        token_type: "bearer".into(),
        ..Default::default()
    }
}
