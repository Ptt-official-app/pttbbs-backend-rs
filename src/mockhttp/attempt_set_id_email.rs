use crate::pttbbs::api::{
    AttemptSetIDEmailParams, AttemptSetIDEmailResult, CONTEXT_SET_ID_EMAIL, create_email_token,
};

pub fn attempt_set_id_email(params: &AttemptSetIDEmailParams) -> AttemptSetIDEmailResult {
    let jwt = create_email_token(&"SYSOP".into(), "", &params.email, CONTEXT_SET_ID_EMAIL);
    AttemptSetIDEmailResult {
        user_id: "SYSOP".into(),
        jwt: jwt.unwrap_or_default(),
    }
}
