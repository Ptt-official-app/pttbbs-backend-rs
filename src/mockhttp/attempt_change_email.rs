use crate::pttbbs::api::{
    AttemptChangeEmailParams, AttemptChangeEmailResult, CONTEXT_CHANGE_EMAIL, create_email_token,
};

pub fn attempt_change_email(params: &AttemptChangeEmailParams) -> AttemptChangeEmailResult {
    let jwt = create_email_token(&"SYSOP".into(), "", &params.email, CONTEXT_CHANGE_EMAIL);
    AttemptChangeEmailResult {
        user_id: "SYSOP".into(),
        jwt: jwt.unwrap_or_default(),
    }
}
