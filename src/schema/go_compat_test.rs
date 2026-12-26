//! Compares what is stored with the fixtures of the Go version, which come from
//! `tools/export-fixtures schema`.

use std::time::Duration;

use mongodb::bson::{Bson, Document, doc};
use redis::AsyncCommands;
use sha2::{Digest, Sha256};

use super::go_values_test::{Secrets, read_state, set_lifetimes, write_state};
use super::init::prepare;
use super::testinit::setup_test;
use super::*;
use crate::db;
use crate::testutil::{block_on, fixture, mongo_database, mongo_dbname, redis_connection};

/// Longer than the time that a test needs, shorter than half a second, so that the remaining
/// lifetimes can be rounded to seconds.
const TTL_TOLERANCE: Duration = Duration::from_millis(400);

macro_rules! name_and_value {
    ($($name:ident),* $(,)?) => {
        [$((stringify!($name), $name)),*]
    };
    ($(&$name:ident),* $(,)?) => {
        [$((stringify!($name), &$name)),*]
    };
}

#[test]
fn the_names_of_fields_and_redis_keys_are_those_of_go() {
    let expected = fixture::document("schema/names.json");
    let names = name_and_value![
        ACCESS_TOKEN_ACCESS_TOKEN_B,
        ACCESS_TOKEN_USER_ID_B,
        ACCESS_TOKEN_UPDATE_NANO_TS_B,
        ARTICLE_BBOARD_ID_B,
        ARTICLE_ARTICLE_ID_B,
        ARTICLE_BOARD_ARTICLE_ID_B,
        ARTICLE_IS_DELETED_B,
        ARTICLE_FILENAME_B,
        ARTICLE_CREATE_TIME_B,
        ARTICLE_MTIME_B,
        ARTICLE_RECOMMEND_B,
        ARTICLE_OWNER_B,
        ARTICLE_FULL_TITLE_B,
        ARTICLE_TITLE_B,
        ARTICLE_MONEY_B,
        ARTICLE_CLASS_B,
        ARTICLE_FILEMODE_B,
        ARTICLE_TITLE_REGEX_B,
        ARTICLE_IDX_B,
        ARTICLE_UPDATE_NANO_TS_B,
        ARTICLE_CONTENT_MTIME_B,
        ARTICLE_CONTENT_MD5_B,
        ARTICLE_CONTENT_B,
        ARTICLE_CONTENT_PREFIX_B,
        ARTICLE_IP_B,
        ARTICLE_HOST_B,
        ARTICLE_BBS_B,
        ARTICLE_CONTENT_UPDATE_NANO_TS_B,
        ARTICLE_SIGNATURE_DBCS_B,
        ARTICLE_SIGNATURE_MD5_B,
        ARTICLE_FIRST_COMMENTS_MD5_B,
        ARTICLE_FIRST_COMMENTS_LAST_TIME_B,
        ARTICLE_FIRST_COMMENTS_UPDATE_NANO_TS_B,
        ARTICLE_N_COMMENTS_B,
        ARTICLE_COMMENTS_UPDATE_NANO_TS_B,
        ARTICLE_RANK_B,
        ARTICLE_RANK_TO_UPDATE_NANO_TS_B,
        ARTICLE_RANK_UPDATE_NANO_TS_B,
        ARTICLE_SUBJECT_TYPE_B,
        ARTICLE_IS_BOTTOM_B,
        BOARD_BBOARD_ID_B,
        BOARD_BRDNAME_B,
        BOARD_IDX_BY_NAME_B,
        BOARD_IDX_BY_CLASS_B,
        BOARD_IS_POPULAR_B,
        CLIENT_CLIENT_ID_B,
        CLIENT_CLIENT_SECRET_B,
        CLIENT_REMOTE_ADDR_B,
        CLIENT_UPDATE_NANO_TS_B,
        COMMENT_BBOARD_ID_B,
        COMMENT_ARTICLE_ID_B,
        COMMENT_COMMENT_ID_B,
        COMMENT_THE_TYPE_B,
        COMMENT_REF_IDS_B,
        COMMENT_IS_DELETED_B,
        COMMENT_DELETE_REASON_B,
        COMMENT_CREATE_TIME_B,
        COMMENT_OWNER_B,
        COMMENT_CONTENT_B,
        COMMENT_IP_B,
        COMMENT_HOST_B,
        COMMENT_MD5_B,
        COMMENT_FIRST_CREATE_TIME_B,
        COMMENT_INFERRED_CREATE_TIME_B,
        COMMENT_NEW_CREATE_TIME_B,
        COMMENT_SORT_TIME_B,
        COMMENT_THE_DATE_B,
        COMMENT_DBCS_B,
        COMMENT_EDIT_NANO_TS_B,
        COMMENT_UPDATE_NANO_TS_B,
        RDB_PREFIX_SEPARATOR,
        RDB_PREFIX_2FA,
        RDB_PREFIX_2FA_ATTEMPT,
        RDB_PREFIX_AUTH_RATE_LIMIT,
        RDB_PREFIX_EMAIL,
        RDB_PREFIX_LOCK,
        RDB_PREFIX_OIDC_OP_CODE,
        RDB_PREFIX_OIDC_OP_REQUEST,
        RDB_PREFIX_OIDC_OP_REQUEST_CHALLENGE,
        RDB_PREFIX_OIDC_OP_REQUEST_IS_AUTH,
        RDB_PREFIX_OIDC_OP_REQUEST_CALLBACK_SECRET,
        RDB_OIDC_OP_REQUEST_TRUE,
        RDB_PREFIX_OIDC_OP_CHALLENGE,
        RDB_PREFIX_OIDC_OP_ACCESS_TOKEN,
        RDB_PREFIX_OIDC_OP_ACCESS_TOKEN_SUBJECT_CLIENTID,
        RDB_PREFIX_OIDC_OP_REFRESH_TOKEN,
        CONTENT_BLOCK_BBOARD_ID_B,
        CONTENT_BLOCK_ARTICLE_ID_B,
        CONTENT_BLOCK_CONTENT_ID_B,
        CONTENT_BLOCK_IDX_B,
        CONTENT_BLOCK_IS_DELETED_B,
        CONTENT_BLOCK_CONTENT_B,
        CONTENT_BLOCK_UPDATE_NANO_TS_B,
        MAN_ARTICLE_BBOARD_ID_B,
        MAN_ARTICLE_ARTICLE_ID_B,
        MAN_ARTICLE_LEVEL_IDX_B,
        MAN_ARTICLE_IS_DELETED_B,
        MAN_ARTICLE_CREATE_TIME_B,
        MAN_ARTICLE_TITLE_B,
        MAN_ARTICLE_FILEMODE_B,
        MAN_ARTICLE_IS_DIR_B,
        MAN_ARTICLE_UPDATE_NANO_TS_B,
        MAN_ARTICLE_CONTENT_MTIME_B,
        MAN_ARTICLE_CONTENT_MD5_B,
        MAN_ARTICLE_CONTENT_B,
        MAN_ARTICLE_CONTENT_ID_B,
        MAN_ARTICLE_IP_B,
        MAN_ARTICLE_HOST_B,
        MAN_ARTICLE_BBS_B,
        MAN_ARTICLE_CONTENT_UPDATE_NANO_TS_B,
        MAN_ARTICLE_IDX_B,
        OIDC_KEY_CLIENT_ID_B,
        OIDC_KEY_KEY_ID_B,
        OIDC_KEY_KEY_B,
        RANK_BBOARD_ID_B,
        RANK_ARTICLE_ID_B,
        RANK_OWNER_B,
        RANK_RANK_B,
        RANK_UPDATE_NANO_TS_B,
        USER_USER_ID_B,
        USER_USERNAME_B,
        USER_ARTICLE_USER_ID_B,
        USER_ARTICLE_BOARD_ID_B,
        USER_ARTICLE_ARTICLE_ID_B,
        USER_ARTICLE_BOARD_ARTICLE_ID_B,
        USER_ARTICLE_READ_UPDATE_NANO_TS_B,
        USER_ARTICLE_ARTICLE_BLOCKED_B,
        USER_ARTICLE_ARTICLE_BLOCKED_REASON_B,
        USER_ARTICLE_ARTICLE_BLOCKED_UPDATE_NANO_TS_B,
        USER_ARTICLE_ARTICLE_REPORTED_B,
        USER_ARTICLE_ARTICLE_REPORTED_REASON_B,
        USER_ARTICLE_ARTICLE_REPORTED_UPDATE_NANO_TS_B,
        USER_BOARD_USER_ID_B,
        USER_EMAIL_USER_ID_B,
        USER_EMAIL_EMAIL_B,
        USER_FAVORITES_USER_ID_B,
        USER_FAVORITES_META_USER_ID_B,
        USER_ID_EMAIL_USER_ID_B,
        USER_ID_EMAIL_ID_EMAIL_B,
        BOARD_TITLE_B,
        BOARD_BRD_ATTR_B,
        BOARD_BOARD_TYPE_B,
        BOARD_CATEGORY_B,
        BOARD_NUSER_B,
        BOARD_BMS_B,
        BOARD_TOTAL_B,
        BOARD_LAST_POST_TIME_B,
        BOARD_UDPATE_TIME_B,
        BOARD_VOTE_LIMIT_LOGINS_B,
        BOARD_POST_LIMIT_LOGINS_B,
        BOARD_VOTE_LIMIT_BADPOST_B,
        BOARD_POST_LIMIT_BADPOST_B,
        BOARD_PARENT_B,
        BOARD_NVOTE_B,
        BOARD_VOTE_CLOSING_TIME_B,
        BOARD_LEVEL_B,
        BOARD_LAST_SET_TIME_B,
        BOARD_POST_EXPIRE_B,
        BOARD_END_GAMBLE_NANO_TS_B,
        BOARD_POST_TYPE_B,
        BOARD_POST_TEMPLATE_B,
        BOARD_FAST_RECOMMEND_PAUSE_B,
        BOARD_IS_DELETED_B,
        BOARD_UPDATE_NANO_TS_B,
        BOARD_GID_B,
        BOARD_BID_B,
        BOARD_CHESS_COUNTRY_B,
        BOARD_IS_OVER18_B,
        BOARD_IS_NO_STATS_B,
        BOARD_IS_GROUP_BOARD_B,
        BOARD_IS_HIDE_B,
        BOARD_IS_POST_MASK_B,
        BOARD_IS_ANONYMOUS_B,
        BOARD_IS_DEFAULT_ANONYMOUS_B,
        BOARD_IS_NO_CREDIT_B,
        BOARD_IS_VOTE_BOARD_B,
        BOARD_IS_WARN_EOL_B,
        BOARD_IS_NO_COMMENT_B,
        BOARD_IS_ANGEL_ANONYMOUS_B,
        BOARD_IS_SYM_LINK_B,
        BOARD_IS_NO_BOO_B,
        BOARD_IS_BOARD_MEMBER_ONLY_POST_B,
        BOARD_IS_GUEST_POST_B,
        BOARD_IS_COOLDOWN_B,
        BOARD_IS_IP_LOG_COMMENT_B,
        BOARD_IS_NO_REPLY_B,
        BOARD_IS_ALIGNED_COMMENT_B,
        BOARD_IS_NO_SELF_DEL_POST_B,
        BOARD_IS_BM_MASK_CONTENT_B,
        BOARD_LEMMY_ID,
        BOARD_LEMMY_UPDATE_NS,
        USER_USERNAME_NS_B,
        USER_REALNAME_B,
        USER_NICKNAME_B,
        USER_IS_GOVERNMENT_ID_B,
        USER_IS_GOVERNMENT_ID_NS_B,
        USER_UFLAG_B,
        USER_USER_LEVEL_B,
        USER_NUMLOGINDAYS_B,
        USER_NUMPOSTS_B,
        USER_FIRSTLOGIN_B,
        USER_LASTLOGIN_B,
        USER_LAST_IP_B,
        USER_LAST_HOST_B,
        USER_MONEY_B,
        USER_PTTEMAIL_B,
        USER_JUSTIFY_B,
        USER_OVER18_B,
        USER_PAGER_UI_TYPE_B,
        USER_PAGER_B,
        USER_INVISIBLE_B,
        USER_EXMAILBOX_B,
        USER_CAREER_B,
        USER_ROLE_B,
        USER_LAST_SEEN_B,
        USER_TIME_SET_ANGEL_B,
        USER_TIME_PLAY_ANGEL_B,
        USER_LAST_SONG_B,
        USER_LOGIN_VIEW_B,
        USER_VLCOUNT_B,
        USER_FIVE_WIN_B,
        USER_FIVE_LOSE_B,
        USER_FIVE_TIE_B,
        USER_CHC_WIN_B,
        USER_CHC_LOSE_B,
        USER_CHC_TIE_B,
        USER_CONN6_WIN_B,
        USER_CONN6_LOSE_B,
        USER_CONN6_TIE_B,
        USER_GO_WIN_B,
        USER_GO_LOSE_B,
        USER_GO_TIE_B,
        USER_DARK_WIN_B,
        USER_DARK_LOSE_B,
        USER_DARK_TIE_B,
        USER_UA_VERSION_B,
        USER_SIGNATURE_B,
        USER_BAD_POST_B,
        USER_MY_ANGEL_B,
        USER_CHESS_ELO_RATING_B,
        USER_TIME_REMOVE_BAD_POST_B,
        USER_TIME_VIOLATE_LAW_B,
        USER_IS_DELETED_B,
        USER_UPDATE_NANO_TS_B,
        USER_USER_LEVEL2_B,
        USER_UPDATE_NANO_TS2_B,
        USER_AVATAR_B,
        USER_AVATAR_NANO_TS_B,
        USER_EMAIL_B,
        USER_EMAIL_NANO_TS_B,
        USER_TWO_FACTOR_ENABLED_B,
        USER_TWO_FACTOR_ENABLED_NANO_TS_B,
        USER_COOLDOWN_NANO_TS_B,
        USER_COOLDOWN_UPDATE_NANO_TS_B,
        USER_POSTTIME_B,
        USER_POSTTIME_UPDATE_NANO_TS_B,
        USER_BOARD_BBOARD_ID_B,
        USER_BOARD_READ_UPDATE_NANO_TS_B,
        USER_BOARD_BOARD_FRIEND_B,
        USER_BOARD_BOARD_FRIEND_UPDATE_NANO_TS_B,
        USER_BOARD_BOARD_BUCKET_B,
        USER_BOARD_BOARD_BUCKET_REASON_B,
        USER_BOARD_BOARD_BUCKET_UPDATE_NANO_TS_B,
        USER_BOARD_BOARD_BLOCKED_B,
        USER_BOARD_BOARD_BLOCKED_REASON_B,
        USER_BOARD_BOARD_BLOCKED_UPDATE_NANO_TS_B,
        USER_BOARD_BOARD_REPORTED_B,
        USER_BOARD_BOARD_REPORTED_REASON_B,
        USER_BOARD_BOARD_REPORTED_UPDATE_NANO_TS_B,
        USER_EMAIL_IS_DEFAULT_B,
        USER_EMAIL_CREATE_NANO_TS_B,
        USER_EMAIL_UPDATE_NANO_TS_B,
        USER_FAVORITES_DOUBLE_BUFFER_IDX_B,
        USER_FAVORITES_FAV_IDX_B,
        USER_FAVORITES_LEVEL_IDX_B,
        USER_FAVORITES_IDX_B,
        USER_FAVORITES_UPDATE_NANO_TS_B,
        USER_FAVORITES_MTIME_B,
        USER_FAVORITES_THE_TYPE_B,
        USER_FAVORITES_ATTR_B,
        USER_FAVORITES_THE_ID_B,
        USER_FAVORITES_FOLDER_TITLE_B,
        USER_FAVORITES_META_DOUBLE_BUFFER_IDX_B,
        USER_FAVORITES_META_UPDATE_NANO_TS_B,
        USER_FAVORITES_META_MTIME_B,
        USER_FAVORITES_META_FAV_NUM_B,
        USER_FAVORITES_NANO_TS_USER_ID_B,
        USER_FAVORITES_NANO_TS_UPDATE_NANO_TS_B,
        USER_ID_EMAIL_IS_SET_B,
        USER_ID_EMAIL_UPDATE_NANO_TS_B,
        USER_VISIT_USER_ID_B,
        USER_VISIT_ACTION_B,
        USER_VISIT_UPDATE_NANO_TS_B,
        REDIS_USER_VISIT_COUNT,
    ];
    for (name, value) in names {
        // Nearly all Go names of fields end in `_b`.
        let go_name = name.strip_suffix("_B").map(|prefix| format!("{prefix}_b"));
        let expected = go_name
            .and_then(|go_name| expected.get(go_name))
            .or_else(|| expected.get(name));
        assert_eq!(expected.and_then(Bson::as_str), Some(value), "{name}");
    }
}

fn collections() -> [(&'static str, &'static CollectionSlot); 23] {
    name_and_value![
        &ACCESS_TOKEN_C,
        &ARTICLE_C,
        &BOARD_C,
        &BOARD_BANUSER_C,
        &BOARD_FRIEND_C,
        &CLIENT_C,
        &COMMENT_C,
        &CONTENT_BLOCK_C,
        &MAN_ARTICLE_C,
        &MAN_CONTENT_BLOCK_C,
        &OIDC_KEY_C,
        &RANK_C,
        &USER_C,
        &USER_ALOHA_C,
        &USER_ARTICLE_C,
        &USER_BOARD_C,
        &USER_EMAIL_C,
        &USER_FAVORITES_C,
        &USER_FAVORITES_META_C,
        &USER_FRIEND_C,
        &USER_ID_EMAIL_C,
        &USER_REJECT_C,
        &USER_VISIT_C,
    ]
}

/// The Go variables, such as `UserArticle_c`, and the names of their collections.
fn go_collections() -> Vec<(String, String)> {
    fixture::document("schema/names.json")
        .into_iter()
        .filter(|(name, _)| name.ends_with("_c"))
        .map(|(name, collection)| (name, collection.as_str().unwrap().to_string()))
        .collect()
}

#[test]
fn the_names_of_collections_are_those_of_go() {
    let _state = setup_test();
    // `UserIDEmail_c` is `USER_ID_EMAIL_C` here.
    let simplified = |name: &str| name.replace('_', "").to_lowercase();
    let mut got: Vec<(String, String)> = collections()
        .iter()
        .map(|(name, slot)| (simplified(name), slot.get().name().to_string()))
        .collect();
    got.sort();
    let mut expected: Vec<(String, String)> = go_collections()
        .into_iter()
        .map(|(name, collection)| (simplified(&name), collection))
        .collect();
    expected.sort();
    assert_eq!(got, expected);
}

/// The output of listIndexes for every collection of the backend that has an index besides `_id_`.
pub(super) async fn indexes() -> Document {
    let database = mongo_database().await;
    let mut names = database.list_collection_names().await.unwrap();
    names.sort();
    let of_backend = go_collections();
    names.retain(|name| of_backend.iter().any(|(_, of_backend)| of_backend == name));
    let mut all = Document::new();
    for name in names {
        let command = doc! { "listIndexes": &name };
        let reply = database.run_command(command).await.unwrap();
        let cursor = reply.get_document("cursor").unwrap();
        let indexes = cursor.get_array("firstBatch").unwrap();
        if indexes.len() > 1 {
            all.insert(name, indexes);
        }
    }
    all
}

/// Since when the server has each index. The time changes when an index is built again.
pub(super) async fn index_ages() -> Vec<String> {
    let database = mongo_database().await;
    let mut ages = Vec::new();
    for name in database.list_collection_names().await.unwrap() {
        let command = doc! {
            "aggregate": &name,
            "pipeline": [{ "$indexStats": {} }],
            "cursor": {},
        };
        let reply = database.run_command(command).await.unwrap();
        let cursor = reply.get_document("cursor").unwrap();
        for index in cursor.get_array("firstBatch").unwrap() {
            let index = index.as_document().unwrap();
            let since = index.get_document("accesses").unwrap();
            let since = since.get_datetime("since").unwrap();
            ages.push(format!("{name} {:?} {since:?}", index.get("name")));
        }
    }
    ages.sort();
    ages
}

/// The text shows the order of the keys, which does not count when documents are compared.
#[track_caller]
pub(super) fn assert_same_text(got: &Document, expected: &Document) {
    for (name, value) in got {
        let expected = expected.get(name);
        assert_eq!(format!("{:?}", Some(value)), format!("{expected:?}"));
    }
    let names = |document: &Document| document.keys().cloned().collect::<Vec<_>>();
    assert_eq!(names(got), names(expected));
}

#[test]
fn the_indexes_are_those_of_go() {
    let _state = setup_test();
    let expected = fixture::document("schema/indexes.json");
    block_on(async { assert_same_text(&indexes().await, &expected) });
}

#[test]
fn a_restart_does_not_touch_the_indexes() {
    let _state = setup_test();
    block_on(async {
        let before = index_ages().await;
        let client = db::Client::new("mongodb", "127.0.0.1", 27017, mongo_dbname())
            .await
            .unwrap();
        prepare(&client).await.unwrap();
        assert_eq!(index_ages().await, before);
    });
}

/// What is stored now, in the form of the fixture, with the values that differ between two runs
/// replaced.
async fn stored_state(secrets: &Secrets) -> Document {
    let database = mongo_database().await;
    let mut mongo = Document::new();
    for name in [
        "access_token",
        "article",
        "board",
        "board_banuser",
        "board_friend",
        "client",
        "comment",
        "content_block",
        "man_article",
        "man_content_block",
        "oidc_key",
        "rank",
        "user",
        "user_aloha",
        "user_email",
        "user_favorites",
        "user_favorites_meta",
        "user_friend",
        "user_id_email",
        "user_read_article",
        "user_read_board",
        "user_reject",
        "user_visit",
    ] {
        let mut cursor = database
            .collection::<Document>(name)
            // `init` creates the client `web` with the time of the call.
            .find(doc! { "client_id": { "$ne": "web" } })
            .projection(doc! { "_id": 0 })
            .sort(doc! {
                "client_id": 1, "key_id": 1, "aid": 1, "cid": 1, "idx": 1,
                "bid": 1, "user_id": 1, "fav_idx": 1,
            })
            .await
            .unwrap();
        let mut found = Vec::new();
        while cursor.advance().await.unwrap() {
            found.push(cursor.deserialize_current().unwrap());
        }
        mongo.insert(name, found);
    }

    let mut connection = redis_connection().await;
    let mut keys: Vec<String> = connection.keys("*").await.unwrap();
    keys.sort();
    let mut redis = Document::new();
    for key in keys {
        let kind: String = redis::cmd("TYPE")
            .arg(&key)
            .query_async(&mut connection)
            .await
            .unwrap();
        let mut value: Vec<String> = match kind.as_str() {
            "set" => connection.smembers(&key).await.unwrap(),
            _ => vec![connection.get(&key).await.unwrap()],
        };
        value.sort();
        let ttl: u64 = connection.pttl(&key).await.unwrap();
        let ttl = Duration::from_millis(ttl);
        let seconds = ttl.as_secs_f64().round();
        let difference = ttl.abs_diff(Duration::from_secs_f64(seconds));
        assert!(difference < TTL_TOLERANCE, "{key}: {ttl:?}");
        redis.insert(key, doc! { "value": value, "ttl_seconds": seconds as i64 });
    }
    without_random_values(doc! { "mongo": mongo, "redis": redis }, secrets)
}

fn without_random_values(state: Document, secrets: &Secrets) -> Document {
    let callback_hash: String = Sha256::digest(&secrets.callback_secret)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let replace = |text: &str| {
        text.replace(&secrets.email_token, "<email token>")
            .replace(&secrets.lock_token, "<lock token>")
            .replace(&callback_hash, "<hash of the callback secret>")
    };
    let mut redis = Document::new();
    for (key, entry) in state.get_document("redis").unwrap() {
        let mut entry = entry.as_document().unwrap().clone();
        let value = entry.get_array("value").unwrap().iter();
        let value: Vec<String> = value
            .map(|item| match item.as_str().unwrap() {
                login if key.starts_with(RDB_PREFIX_OIDC_OP_REQUEST_IS_AUTH) => {
                    without_login_time(login)
                }
                item => replace(item),
            })
            .collect();
        entry.insert("value", value);
        redis.insert(replace(key), entry);
    }
    let mut keys: Vec<String> = redis.keys().cloned().collect();
    keys.sort();
    let redis: Document = keys
        .into_iter()
        .map(|key| (key.clone(), redis.get(&key).unwrap().clone()))
        .collect();
    let mut state = state.get_document("mongo").unwrap().clone();
    for (name, documents) in state.iter_mut() {
        for document in documents.as_array_mut().unwrap() {
            let document = document.as_document_mut().unwrap();
            let mut fields: Vec<_> = std::mem::take(document).into_iter().collect();
            fields[..fields_of_filter(name)].sort_by(|(a, _), (b, _)| a.cmp(b));
            document.extend(fields);
        }
    }
    state.extend(redis);
    state
}

/// A created document starts with the fields of the filter in a random order: MongoDB does not keep
/// their order, and Go has none in a map.
fn fields_of_filter(collection: &str) -> usize {
    match collection {
        "access_token" | "user_read_board" => 2,
        "article" | "comment" | "man_article" | "rank" | "user_favorites" | "user_read_article" => {
            3
        }
        "content_block" | "man_content_block" => 4,
        _ => 0,
    }
}

/// `{"sub":"SYSOP","auth_time":"<RFC 3339 with a fraction>"}`
fn without_login_time(login: &str) -> String {
    let (start, time) = login.split_once("\"auth_time\":\"").unwrap();
    let time = time.strip_suffix("\"}").unwrap();
    chrono::DateTime::parse_from_rfc3339(time).unwrap();
    format!("{start}\"auth_time\":<time>}}")
}

fn fixture_secrets(state: &Document) -> Secrets {
    let text = |name: &str| {
        let secrets = state.get_document("secrets").unwrap();
        secrets.get_str(name).unwrap().to_string()
    };
    Secrets {
        email_token: text("email_token"),
        lock_token: text("lock_token"),
        callback_secret: text("callback_secret"),
    }
}

#[test]
fn the_stored_values_are_those_of_go() {
    let _state = setup_test();
    let _lifetimes = set_lifetimes();
    let expected = fixture::document("schema/state.json");
    let expected = without_random_values(expected.clone(), &fixture_secrets(&expected));
    block_on(async {
        let secrets = write_state().await;
        assert_same_text(&stored_state(&secrets).await, &expected);
    });
}

#[test]
fn the_values_that_go_stored_can_be_read() {
    let _state = setup_test();
    let _lifetimes = set_lifetimes();
    let state = fixture::document("schema/state.json");
    block_on(async {
        let database = mongo_database().await;
        for (name, documents) in state.get_document("mongo").unwrap() {
            let documents = documents.as_array().unwrap().iter();
            let documents = documents.map(|document| document.as_document().unwrap());
            database
                .collection::<Document>(name)
                .insert_many(documents)
                .await
                .unwrap();
        }
        let mut connection = redis_connection().await;
        for (key, entry) in state.get_document("redis").unwrap() {
            let entry = entry.as_document().unwrap();
            let value = entry.get_array("value").unwrap().iter();
            let value: Vec<&str> = value.map(|item| item.as_str().unwrap()).collect();
            let is_set = key.starts_with(RDB_PREFIX_OIDC_OP_ACCESS_TOKEN_SUBJECT_CLIENTID);
            let () = if is_set {
                connection.sadd(key, value).await.unwrap()
            } else {
                connection.set(key, value[0]).await.unwrap()
            };
            let seconds = entry.get_i64("ttl_seconds").unwrap();
            let () = connection.expire(key, seconds).await.unwrap();
        }

        read_state(&fixture_secrets(&state)).await;
    });
}
