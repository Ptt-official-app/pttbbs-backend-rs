use crate::gocompat::error::Result;
use crate::pttbbs::bbs::UUserID;
use crate::schema::{self, UserPermInfo};

pub async fn get_user_perm_info(user_id: &UUserID) -> Result<Option<UserPermInfo>> {
    schema::get_user_perm_info(user_id).await
}
