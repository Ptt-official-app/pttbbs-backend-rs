use crate::pttbbs::api::{GetEmailTokenInfoParams, GetEmailTokenInfoResult, verify_email_jwt};

pub fn get_email_token_info(params: &GetEmailTokenInfoParams) -> GetEmailTokenInfoResult {
    let claim = verify_email_jwt(&params.jwt, &params.context.0).unwrap_or_default();
    GetEmailTokenInfoResult {
        user_id: claim.uuser_id.into(),
        client_info: claim.client_info,
        email: claim.email,
        ..Default::default()
    }
}
