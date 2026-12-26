use super::ClientInfo;
use crate::gocompat::json;
use crate::schema::{Client, get_client};

/// `None` if the client is not valid.
pub async fn check_client(client_id: &str, _client_secret: &str) -> Option<Client> {
    get_client(client_id).await.ok()
}

pub fn get_client_info(client: &Client) -> String {
    let client_info = ClientInfo {
        client_id: client.client_id.clone(),
        client_type: client.client_type.clone(),
    };
    json::to_string(&client_info).unwrap_or_default()
}
