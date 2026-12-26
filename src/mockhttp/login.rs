use crate::go_struct;
use crate::gocompat::jwt::sign_hs256;
use crate::pttbbs::api::{JWT_SECRET, LoginParams, LoginResult};
use crate::pttbbs::types::now_ts;

go_struct! {
    pub struct TokenClaims {
        pub exp: isize => Exp json:"exp";
    }
}

pub fn login(params: &LoginParams) -> LoginResult {
    LoginResult {
        user_id: params.username.clone().into(),
        jwt: create_token(),
        token_type: "bearer".into(),
        ..Default::default()
    }
}

pub fn create_token() -> String {
    let claims = TokenClaims {
        exp: now_ts().0 as isize + 72 * 3600,
    };
    sign_hs256(&claims, &JWT_SECRET.get()).unwrap_or_default()
}
