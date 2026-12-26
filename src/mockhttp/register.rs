use super::login::create_token;
use crate::pttbbs::api::{RegisterParams, RegisterResult};

pub fn register(params: &RegisterParams) -> RegisterResult {
    RegisterResult {
        user_id: params.username.clone().into(),
        jwt: create_token(),
        token_type: "bearer".into(),
        ..Default::default()
    }
}
