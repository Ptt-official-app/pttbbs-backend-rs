use std::sync::OnceLock;

use mongodb::bson::{Bson, Document};

use super::*;
use crate::configutil::Global;
use crate::db::{self, Collection, RedisClient};
use crate::gocompat::error::{Error, Result};
use crate::gocompat::{GoStruct, Map, Slice};
#[cfg(test)]
use crate::testutil::redis_db;
use crate::types::{CLIENT_TYPE_WEB, WEB_CLIENT_ID};

static MONGO_CLIENT: OnceLock<db::Client> = OnceLock::new();
static RDB: OnceLock<RedisClient> = OnceLock::new();

/// The data of the backend is in DB 0.
#[cfg(not(test))]
fn redis_db() -> i64 {
    0
}

/// A collection that [`init`] opens: `ARTICLE_C.get().find(..)`.
pub struct CollectionSlot(Global<Option<Collection>>);

impl CollectionSlot {
    pub(super) const fn new() -> Self {
        CollectionSlot(Global::new(|| None))
    }

    /// Panics before [`init`].
    pub fn get(&self) -> Collection {
        let Some(collection) = self.0.get() else {
            panic!("schema::init has not opened the collection");
        };
        collection
    }

    pub(super) fn set(&self, collection: Collection) {
        self.0.set(Some(collection));
    }
}

/// Panics before [`init`].
pub(super) fn rdb() -> &'static RedisClient {
    let Some(rdb) = RDB.get() else {
        panic!("schema::init has not opened Redis");
    };
    rdb
}

/// Connects to MongoDB, creates the missing indexes, prepares the connection to Redis and stores
/// the client `web`. Only the first call does so, even if it fails after connecting to MongoDB.
pub async fn init() -> Result<()> {
    if MONGO_CLIENT.get().is_some() {
        return Ok(());
    }
    let client = db::Client::new(
        &MONGO_PROTOCOL.get(),
        &MONGO_HOST.get(),
        MONGO_PORT.get(),
        &MONGO_DBNAME.get(),
    )
    .await
    .inspect_err(|e| tracing::error!("unable to new client: e: {e}"))?;
    let client = MONGO_CLIENT.get_or_init(|| client);

    prepare(client).await
}

/// What a start does with the database after connecting.
pub(super) async fn prepare(client: &db::Client) -> Result<()> {
    open_collections(client).await?;
    assert_all_fields()?;
    RDB.get_or_init(|| RedisClient::new(&REDIS_HOST.get(), redis_db()));

    let web_client = Client::new(
        WEB_CLIENT_ID.to_string(),
        CLIENT_TYPE_WEB.into(),
        Slice::from(vec![]),
        String::new(),
    );
    update_client(&web_client).await
}

async fn open_collections(client: &db::Client) -> Result<()> {
    let open = |slot: &CollectionSlot, name: &str| slot.set(client.collection(name));

    open(&ACCESS_TOKEN_C, "access_token");
    create_index(&ACCESS_TOKEN_C, &[ACCESS_TOKEN_USER_ID_B]).await?;

    open(&ARTICLE_C, "article");
    let by_id = [ARTICLE_BBOARD_ID_B, ARTICLE_ARTICLE_ID_B];
    create_index(&ARTICLE_C, &by_id).await?;
    let by_owner = [ARTICLE_OWNER_B, ARTICLE_CREATE_TIME_B];
    create_index(&ARTICLE_C, &by_owner).await?;
    let by_title_and_time = [
        ARTICLE_BBOARD_ID_B,
        ARTICLE_TITLE_REGEX_B,
        ARTICLE_CREATE_TIME_B,
    ];
    create_index(&ARTICLE_C, &by_title_and_time).await?;
    let by_title = [ARTICLE_BBOARD_ID_B, ARTICLE_TITLE_REGEX_B, ARTICLE_IDX_B];
    create_index(&ARTICLE_C, &by_title).await?;
    create_index(&ARTICLE_C, &[ARTICLE_BBOARD_ID_B, ARTICLE_IDX_B]).await?;
    create_index(&ARTICLE_C, &[ARTICLE_BBOARD_ID_B, ARTICLE_IS_BOTTOM_B]).await?;

    let content_block_keys = [
        CONTENT_BLOCK_BBOARD_ID_B,
        CONTENT_BLOCK_ARTICLE_ID_B,
        CONTENT_BLOCK_CONTENT_ID_B,
        CONTENT_BLOCK_IDX_B,
    ];
    open(&CONTENT_BLOCK_C, "content_block");
    create_index(&CONTENT_BLOCK_C, &content_block_keys).await?;

    open(&MAN_ARTICLE_C, "man_article");
    let by_id = [MAN_ARTICLE_BBOARD_ID_B, MAN_ARTICLE_ARTICLE_ID_B];
    create_index(&MAN_ARTICLE_C, &by_id).await?;
    let by_level = [
        MAN_ARTICLE_BBOARD_ID_B,
        MAN_ARTICLE_LEVEL_IDX_B,
        MAN_ARTICLE_IDX_B,
    ];
    create_index(&MAN_ARTICLE_C, &by_level).await?;

    open(&MAN_CONTENT_BLOCK_C, "man_content_block");
    create_index(&MAN_CONTENT_BLOCK_C, &content_block_keys).await?;

    open(&BOARD_C, "board");
    create_index(&BOARD_C, &[BOARD_BBOARD_ID_B]).await?;
    create_index(&BOARD_C, &[BOARD_BRDNAME_B]).await?;
    create_index(&BOARD_C, &[BOARD_IDX_BY_CLASS_B]).await?;
    create_index(&BOARD_C, &[BOARD_IDX_BY_NAME_B]).await?;
    create_index(&BOARD_C, &[BOARD_IS_POPULAR_B]).await?;

    open(&BOARD_BANUSER_C, "board_banuser");
    open(&BOARD_FRIEND_C, "board_friend");
    open(&CLIENT_C, "client");

    open(&COMMENT_C, "comment");
    let by_sort_time = [
        COMMENT_BBOARD_ID_B,
        COMMENT_ARTICLE_ID_B,
        COMMENT_SORT_TIME_B,
    ];
    create_index(&COMMENT_C, &by_sort_time).await?;
    let by_update_time = [
        COMMENT_BBOARD_ID_B,
        COMMENT_ARTICLE_ID_B,
        COMMENT_UPDATE_NANO_TS_B,
    ];
    create_index(&COMMENT_C, &by_update_time).await?;

    open(&OIDC_KEY_C, "oidc_key");
    create_unique_index(&OIDC_KEY_C, &[OIDC_KEY_CLIENT_ID_B, OIDC_KEY_KEY_ID_B]).await?;

    open(&RANK_C, "rank");
    let by_owner = [RANK_BBOARD_ID_B, RANK_ARTICLE_ID_B, RANK_OWNER_B];
    create_unique_index(&RANK_C, &by_owner).await?;

    open(&USER_C, "user");
    create_unique_index(&USER_C, &[USER_USER_ID_B]).await?;
    create_unique_index(&USER_C, &[USER_USERNAME_B]).await?;

    open(&USER_ALOHA_C, "user_aloha");

    open(&USER_FAVORITES_C, "user_favorites");
    create_index(&USER_FAVORITES_C, &[USER_FAVORITES_USER_ID_B]).await?;

    open(&USER_FAVORITES_META_C, "user_favorites_meta");
    create_index(&USER_FAVORITES_META_C, &[USER_FAVORITES_META_USER_ID_B]).await?;

    open(&USER_FRIEND_C, "user_friend");

    open(&USER_ARTICLE_C, "user_read_article");
    create_index(&USER_ARTICLE_C, &[USER_ARTICLE_USER_ID_B]).await?;
    // point lookup of the upserts in UpdateUserReadArticle(s) and FindUserReadArticles.
    let by_id = [
        USER_ARTICLE_USER_ID_B,
        USER_ARTICLE_BOARD_ID_B,
        USER_ARTICLE_ARTICLE_ID_B,
    ];
    create_index(&USER_ARTICLE_C, &by_id).await?;
    // FindUserReadArticlesByBoardArticleIDs.
    let by_board_article_id = [USER_ARTICLE_USER_ID_B, USER_ARTICLE_BOARD_ARTICLE_ID_B];
    create_index(&USER_ARTICLE_C, &by_board_article_id).await?;

    open(&USER_BOARD_C, "user_read_board");
    create_index(&USER_BOARD_C, &[USER_BOARD_USER_ID_B]).await?;

    open(&USER_REJECT_C, "user_reject");

    open(&USER_VISIT_C, "user_visit");
    create_index(&USER_VISIT_C, &[USER_BOARD_USER_ID_B]).await?;

    open(&USER_ID_EMAIL_C, "user_id_email");
    create_unique_index(&USER_ID_EMAIL_C, &[USER_ID_EMAIL_USER_ID_B]).await?;
    create_unique_index(&USER_ID_EMAIL_C, &[USER_ID_EMAIL_ID_EMAIL_B]).await?;

    open(&USER_EMAIL_C, "user_email");
    create_unique_index(&USER_EMAIL_C, &[USER_EMAIL_USER_ID_B]).await?;
    create_unique_index(&USER_EMAIL_C, &[USER_EMAIL_EMAIL_B]).await?;

    create_unique_index(&CLIENT_C, &[CLIENT_CLIENT_ID_B]).await
}

async fn create_index(slot: &CollectionSlot, fields: &[&str]) -> Result<()> {
    let created = slot.get().create_index(ascending(fields), None).await;
    created.inspect_err(|e| tracing::error!("unable to create idx {fields:?}: e: {e}"))
}

async fn create_unique_index(slot: &CollectionSlot, fields: &[&str]) -> Result<()> {
    let created = slot.get().create_unique_index(ascending(fields)).await;
    created.inspect_err(|e| tracing::error!("unable to create idx {fields:?}: e: {e}"))
}

fn ascending(fields: &[&str]) -> Document {
    let ascending = Bson::Int32(1);
    fields
        .iter()
        .map(|field| (field.to_string(), ascending.clone()))
        .collect()
}

/// Keeps the connections open, as in Go.
pub fn close() -> Result<()> {
    Ok(())
}

/// The key of the Go field in MongoDB, or an empty string if it has none.
pub fn get_bson_name<T: GoStruct + Default>(field_name: &str) -> &'static str {
    let empty = T::default();
    let field = empty.fields().iter().find(|f| f.go_name == field_name);
    let tag = field.map_or("", |field| field.tag("bson"));
    tag.split_once(',').map_or(tag, |(name, _)| name)
}

/// The projection that reads the fields of `Fields` from documents of the type `T`.
pub fn get_fields<T: GoStruct + Default, Fields: GoStruct + Default>() -> Map<String, bool> {
    let fields = Fields::default().fields().iter();
    fields
        .map(|field| (get_bson_name::<T>(field.go_name).to_string(), true))
        .collect()
}

/// Every field of `Fields` must have the same name in MongoDB as the field of `T`.
pub fn assert_fields<T: GoStruct + Default, Fields: GoStruct + Default>() -> Result<()> {
    let types = format!(
        "({}/{})",
        Fields::default().struct_name(),
        T::default().struct_name()
    );
    for field in Fields::default().fields() {
        let name = field.go_name;
        let expected = get_bson_name::<T>(name);
        if expected.is_empty() {
            return Err(Error::from_display(format!(
                "invalid fieldName: {types}: field: {name}"
            )));
        }
        let bson_name = get_bson_name::<Fields>(name);
        if bson_name != expected {
            return Err(Error::from_display(format!(
                "invalid bsonName: {types}: field: {name} bson: {bson_name} expected: {expected} "
            )));
        }
    }
    Ok(())
}

/// Every type with parts that are read or written on their own.
pub(super) fn assert_all_fields() -> Result<()> {
    assert_article_fields()?;
    assert_board_fields()?;
    assert_comment_fields()?;
    assert_user_article_fields()?;
    assert_user_board_fields()?;
    assert_user_fields()?;
    assert_user_favorites_meta()?;
    assert_user_favorites()?;
    assert_content_block_fields()?;
    assert_man_article_fields()
}
