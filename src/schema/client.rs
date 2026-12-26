use super::utils::not_found_if;
use super::{CollectionSlot, ERR_CLIENT_ALREADY_EXISTS, ERR_NO_MATCH};
use crate::db::ERR_NO_DOCUMENTS;
use crate::gocompat::error::Result;
use crate::gocompat::{Duration, Slice};
use crate::oidc::oidc::{
    AUTH_METHOD_NONE, AuthMethod, GRANT_TYPE_BEARER, GRANT_TYPE_CODE, GRANT_TYPE_REFRESH_TOKEN,
    GrantType, RESPONSE_TYPE_CODE, RESPONSE_TYPE_ID_TOKEN, RESPONSE_TYPE_ID_TOKEN_ONLY,
    ResponseType,
};
use crate::oidc::op::{
    ACCESS_TOKEN_TYPE_JWT, APPLICATION_TYPE_NATIVE, APPLICATION_TYPE_USER_AGENT, AccessTokenType,
    ApplicationType,
};
use crate::types::{
    ACCESS_TOKEN_EXPIRE_TS_DURATION, CLIENT_TYPE_WEB, ClientType, FRONTEND_LOGIN_URL, NanoTS,
    now_nano_ts,
};
use crate::{bson_m, go_struct};

pub static CLIENT_C: CollectionSlot = CollectionSlot::new();

go_struct! {
    /// 可信任的 app-client
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Client {
        pub client_id: String => ClientID bson: "client_id";

        pub client_name: String => ClientName bson: "client_name";

        pub the_application_type: ApplicationType => TheApplicationType bson: "apptype";
        pub the_access_token_type: AccessTokenType => TheAccessTokenType bson: "token_type";
        pub the_redirect_uris: Slice<String> => TheRedirectURIs bson: "redirect_uris";
        pub the_post_logout_redirect_uris: Slice<String> => ThePostLogoutRedirectURIs
            bson: "logout_redirect_uris";
        pub the_response_types: Slice<ResponseType> => TheResponseTypes bson: "resps";
        pub the_grant_types: Slice<GrantType> => TheGrantTypes bson: "grants";

        pub client_type: ClientType => ClientType bson: "client_type";
        pub remote_addr: String => RemoteAddr bson: "ip";
        pub update_nano_ts: NanoTS => UpdateNanoTS bson: "update_nano_ts";
    }
}

/// The methods of `op.Client`.
impl Client {
    pub fn access_token_type(&self) -> AccessTokenType {
        self.the_access_token_type
    }

    pub fn application_type(&self) -> ApplicationType {
        self.the_application_type
    }

    /// The authentication method (client_secret_basic, client_secret_post, none, private_key_jwt)
    pub fn auth_method(&self) -> AuthMethod {
        AUTH_METHOD_NONE.into()
    }

    pub fn clock_skew(&self) -> Duration {
        Duration(0)
    }

    pub fn dev_mode(&self) -> bool {
        false
    }

    pub fn get_id(&self) -> &str {
        &self.client_id
    }

    pub fn grant_types(&self) -> &Slice<GrantType> {
        &self.the_grant_types
    }

    pub fn id_token_lifetime(&self) -> Duration {
        ACCESS_TOKEN_EXPIRE_TS_DURATION.get()
    }

    pub fn id_token_userinfo_claims_assertion(&self) -> bool {
        true
    }

    pub fn is_scope_allowed(&self, _scope: &str) -> bool {
        true
    }

    /// Where the user (agent) is redirected to log in.
    pub fn login_url(&self, auth_request_id: &str) -> String {
        format!(
            "{}?authRequestID={auth_request_id}",
            FRONTEND_LOGIN_URL.get()
        )
    }

    pub fn post_logout_redirect_uris(&self) -> &Slice<String> {
        &self.the_post_logout_redirect_uris
    }

    pub fn redirect_uris(&self) -> &Slice<String> {
        &self.the_redirect_uris
    }

    pub fn response_types(&self) -> &Slice<ResponseType> {
        &self.the_response_types
    }

    pub fn restrict_additional_access_token_scopes(&self, scopes: Slice<String>) -> Slice<String> {
        scopes
    }

    pub fn restrict_additional_id_token_scopes(&self, scopes: Slice<String>) -> Slice<String> {
        scopes
    }
}

pub const CLIENT_CLIENT_ID_B: &str = "client_id";
/// There is no such field.
pub const CLIENT_CLIENT_SECRET_B: &str = "";
pub const CLIENT_REMOTE_ADDR_B: &str = "ip";
pub const CLIENT_UPDATE_NANO_TS_B: &str = "update_nano_ts";

impl Client {
    pub fn new(
        client_id: String,
        client_type: ClientType,
        redirect_uris: Slice<String>,
        remote_addr: String,
    ) -> Self {
        let application_type = if client_type == CLIENT_TYPE_WEB {
            APPLICATION_TYPE_USER_AGENT
        } else {
            APPLICATION_TYPE_NATIVE
        };
        let response_types = [
            RESPONSE_TYPE_CODE,
            RESPONSE_TYPE_ID_TOKEN,
            RESPONSE_TYPE_ID_TOKEN_ONLY,
        ];
        let grant_types = [GRANT_TYPE_BEARER, GRANT_TYPE_CODE, GRANT_TYPE_REFRESH_TOKEN];

        Client {
            client_id,

            the_application_type: application_type,
            the_access_token_type: ACCESS_TOKEN_TYPE_JWT,
            the_redirect_uris: redirect_uris,

            the_response_types: response_types.map(ResponseType::from).into_iter().collect(),

            the_grant_types: grant_types.map(GrantType::from).into_iter().collect(),

            client_type,
            remote_addr,
            update_nano_ts: now_nano_ts(),
            ..Client::default()
        }
    }
}

/// Inserts a new client and never modifies an existing one:
/// redirect_uris of an existing client decide where OIDC codes are delivered.
pub async fn create_client(c: &Client) -> Result<()> {
    let query = bson_m! { CLIENT_CLIENT_ID_B => c.client_id };
    let r = CLIENT_C.get().create_only(&query, c).await?;
    if r.upserted_count == 0 {
        return Err(ERR_CLIENT_ALREADY_EXISTS);
    }
    Ok(())
}

pub async fn update_client(c: &Client) -> Result<()> {
    let client_c = CLIENT_C.get();
    let mut query = bson_m! { CLIENT_CLIENT_ID_B => c.client_id };
    let r = client_c.create_only(&query, c).await?;
    if r.upserted_count > 0 {
        return Ok(());
    }

    query.set(
        CLIENT_UPDATE_NANO_TS_B,
        &bson_m! { "$lt" => c.update_nano_ts },
    );
    let r = client_c.update_one_only(&query, c).await?;
    if r.matched_count == 0 {
        return Err(ERR_NO_MATCH);
    }
    Ok(())
}

/// Err: `ERR_NOT_FOUND`
pub async fn get_client(client_id: &str) -> Result<Client> {
    let query = bson_m! { CLIENT_CLIENT_ID_B => client_id.to_string() };
    let found = CLIENT_C.get().find_one(&query, None).await;
    found.map_err(not_found_if(ERR_NO_DOCUMENTS))
}
