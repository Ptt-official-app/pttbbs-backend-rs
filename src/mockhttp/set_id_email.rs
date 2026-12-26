use crate::pttbbs::api::{SetIDEmailParams, SetIDEmailResult};
use crate::pttbbs::bbs::UUserID;

pub fn set_id_email(_params: &SetIDEmailParams) -> SetIDEmailResult {
    SetIDEmailResult {
        user_id: UUserID::from("SYSOP"),
        email: "test@ptt.test".into(),
        ..Default::default()
    }
}
