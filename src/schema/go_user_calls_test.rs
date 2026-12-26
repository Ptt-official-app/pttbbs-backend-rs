//! Makes the calls that `tools/schema/user_calls_test.go` has recorded, and compares the results and
//! what MongoDB executes.

use std::panic::{AssertUnwindSafe, catch_unwind};

use mongodb::Database;
use mongodb::bson::{Bson, Document, RawDocumentBuf, doc};
use redis::AsyncCommands;

use super::go_article_commands_test::{take_executed, text, with_sorted_keys};
use super::go_user_arguments_test::*;
use super::testinit::setup_test;
use super::*;
use crate::db::command_log::Recording;
use crate::go_struct;
use crate::gocompat::bson::{elements, to_bson};
use crate::gocompat::error::Result;
use crate::gocompat::structs::GoStruct;
use crate::gocompat::{GoValue, Map, Slice};
use crate::pttbbs::bbs;
use crate::testutil::{block_on, fixture, mongo_database, mongo_dbname, redis_connection};
use crate::types::{
    EXPIRE_USER_ID_EMAIL_IS_NOT_SET_NANO_TS, EXPIRE_USER_ID_EMAIL_IS_SET_NANO_TS, now_nano_ts,
};

const MINUTE: i64 = 60 * 1_000_000_000;

go_struct! {
    #[derive(Debug)]
    struct Call {
        name: String => Name bson: "name";
        args: Arguments => Args bson: "args";
        error: String => Error bson: "error";
        results: Bson => Results bson: "results";
        /// Nil when they are not compared.
        executed: Slice<Bson> => Executed bson: "executed";
    }
}

type Arguments = Slice<Bson>;

fn arg<T: GoValue + Default>(args: &Arguments, i: usize) -> T {
    let document = RawDocumentBuf::try_from(&doc! { "value": args[i].clone() }).unwrap();
    let (_, value) = elements(document.as_bytes())
        .unwrap()
        .next()
        .unwrap()
        .unwrap();
    let mut argument = T::default();
    argument.bson_decode(value).unwrap();
    argument
}

fn bson<T: GoValue>(value: T) -> Bson {
    to_bson(&value).unwrap()
}

fn some<T: GoValue>(result: Result<T>) -> Result<Vec<Bson>> {
    result.map(|value| vec![bson(value)])
}

fn none(result: Result<()>) -> Result<Vec<Bson>> {
    result.map(|()| vec![])
}

#[test]
fn conversions_have_the_results_of_go() {
    let _state = setup_test();
    repeat_calls("schema/user_conversions.bson", None);
}

#[test]
fn every_call_has_the_result_and_the_commands_of_go() {
    let _state = setup_test();
    let recording = Recording::start();
    repeat_calls("schema/user_calls.bson", Some(&recording));
}

#[track_caller]
fn repeat_calls(file: &str, recording: Option<&Recording>) {
    let calls: Slice<Call> = fixture::bson_var(file, "calls");
    assert!(!calls.is_empty());
    let database = &block_on(mongo_database());
    for (i, call) in calls.iter().enumerate() {
        let run = AssertUnwindSafe(|| block_on(run(&call.name, &call.args, database)));
        let (results, error) = match catch_unwind(run) {
            Ok(Ok(results)) => (Bson::Array(results), String::new()),
            Ok(Err(e)) => (
                Bson::Null,
                e.to_string().replace(mongo_dbname(), "<database>"),
            ),
            Err(_) => (Bson::Null, "panic".to_string()),
        };
        let name = format!("call {i}: {}({:?})", call.name, call.args);
        assert_eq!(error, call.error, "{name}");
        // The text shows the order of the keys, which does not count when documents are compared.
        assert_eq!(
            format!("{results:?}"),
            format!("{:?}", call.results),
            "{name}"
        );

        let executed = recording.map(take_executed).unwrap_or_default();
        if call.executed.is_nil() {
            continue;
        }
        let executed: Vec<String> = executed
            .into_iter()
            .map(|entry| text(&without_map_order(without_current_time(entry))))
            .collect();
        let expected = call.executed.iter();
        let expected: Vec<String> = expected
            .map(|entry| text(entry.as_document().unwrap()))
            .collect();
        assert_eq!(executed, expected, "{name}");
    }
}

/// `withoutCurrentTime`
fn without_current_time(document: Document) -> Document {
    fn replaced(value: Bson, now: i64) -> Bson {
        match value {
            Bson::Document(fields) => {
                let fields = fields.into_iter();
                Bson::Document(fields.map(|(k, v)| (k, replaced(v, now))).collect())
            }
            Bson::Array(items) => items.into_iter().map(|item| replaced(item, now)).collect(),
            Bson::Int64(time) => match now.wrapping_sub(time) {
                0..MINUTE => "now".into(),
                ago if (10 * MINUTE..11 * MINUTE).contains(&ago) => "10 minutes ago".into(),
                _ => value,
            },
            value => value,
        }
    }
    let now = now_nano_ts().0;
    let fields = document.into_iter();
    fields.map(|(k, v)| (k, replaced(v, now))).collect()
}

/// `withoutMapOrder`
fn without_map_order(mut entry: Document) -> Document {
    let command = entry.get_document_mut("command").unwrap();
    if let Ok(update) = command.get_document_mut("u")
        && let Ok(fields) = update.get_document("$set")
        && fields.len() == 2
    {
        let fields = with_sorted_keys(fields.clone().into());
        update.insert("$set", fields);
    }
    entry
}

async fn stored(database: &Database, collection: &str) -> Vec<Bson> {
    let mut cursor = database
        .collection::<Document>(collection)
        .find(doc! {})
        .projection(doc! { "_id": 0 })
        .sort(doc! {
            "bid": 1, "aid": 1, "user_id": 1, "email": 1, "dbuffer_idx": 1, "fav_idx": 1,
        })
        .await
        .unwrap();
    let mut found = Vec::new();
    while cursor.advance().await.unwrap() {
        let document = without_current_time(cursor.deserialize_current().unwrap());
        found.push(with_sorted_keys(document.into()));
    }
    found
}

/// The fields of a type like `reflect.VisibleFields` gives them, and how the empty value is stored.
fn describe(name: &str) -> Vec<Bson> {
    macro_rules! describe {
        ($($type:ident),* $(,)?) => {
            match name {
                $(stringify!($type) => {
                    let value = $type::default();
                    let tags = value.fields().iter();
                    let tags = tags.map(|field| format!("{} {}", field.go_name, field.tag("bson")));
                    vec![bson(tags.collect::<Slice<String>>()), bson(value)]
                })*
                name => panic!("unknown type: {name}"),
            }
        };
    }
    describe!(
        Board,
        BoardQuery,
        BoardBanUser,
        BoardBid,
        BoardDetail,
        BoardFriend,
        BoardID,
        BoardIsPopular,
        BoardLemmyInfo,
        BoardPermInfo,
        BoardSummary,
        User,
        UserQuery,
        UserAloha,
        UserBoard,
        UserDetail,
        UserFriend,
        UserInfoSummary,
        UserIsGovernmentID,
        UserIsGovernmentIDOver18,
        UserNameInfo,
        UserNewInfo,
        UserPermInfo,
        UserPosttime,
        UserProfile,
        UserReadArticle,
        UserReadArticleQuery,
        UserReadBoard,
        UserReadBoardQuery,
        UserReject,
        UserUsername,
        UserUsernameOver18,
        UserVisit,
        UserEmail,
        UserIDEmail,
        FolderMeta,
        UserFavoriteID,
        UserFavorites,
        UserFavoritesQuery,
        UserFavoritesMeta,
        UserFavoritesMetaSummary,
        UserFavoritesNanoTS
    )
}

async fn run(name: &str, a: &Arguments, database: &Database) -> Result<Vec<Bson>> {
    if let Some(name) = name.strip_prefix("type ") {
        return Ok(describe(name));
    }
    match name {
        "rustStore" => {
            let document = a[1].as_document().unwrap();
            let collection = database.collection::<Document>(a[0].as_str().unwrap());
            collection.insert_one(document).await.unwrap();
            Ok(vec![])
        }
        "rustStored" => {
            let found = stored(database, a[0].as_str().unwrap()).await;
            Ok(vec![found.into()])
        }
        "rustEmpty" => {
            let collection = database.collection::<Document>(a[0].as_str().unwrap());
            collection.delete_many(doc! {}).await.unwrap();
            Ok(vec![])
        }
        "rustSetRawVisitCount" => {
            let mut connection = redis_connection().await;
            let text = a[0].as_str().unwrap();
            let () = connection.set(REDIS_USER_VISIT_COUNT, text).await.unwrap();
            Ok(vec![])
        }
        "rustIDEmailExpirations" => Ok(vec![
            bson(EXPIRE_USER_ID_EMAIL_IS_SET_NANO_TS.get()),
            bson(EXPIRE_USER_ID_EMAIL_IS_NOT_SET_NANO_TS.get()),
        ]),
        "SetLevelIdx" => run_favorites(name, a).await,
        name if name.contains("Fav") => run_favorites(name, a).await,
        name if name.contains("User") => run_user(name, a).await,
        name => run_board(name, a).await,
    }
}

async fn run_board(name: &str, a: &Arguments) -> Result<Vec<Bson>> {
    match name {
        "UpdateBoardSummaries" => {
            let summaries: Slice<BoardSummary> = arg(a, 0);
            none(update_board_summaries(&summaries, arg(a, 1)).await)
        }
        "UpdateBoardDetails" => {
            let details: Slice<BoardDetail> = arg(a, 0);
            none(update_board_details(&details, arg(a, 1)).await)
        }
        "GetBoardSummary" => some(get_board_summary(&arg(a, 0)).await),
        "GetBoardPermInfo" => some(get_board_perm_info(&arg(a, 0)).await),
        "GetBoardLemmyInfo" => some(get_board_lemmy_info(&arg(a, 0)).await),
        "GetBoardIsPopular" => some(get_board_is_popular(&arg(a, 0)).await),
        "GetBoardDetail" => {
            let fields: Map<String, bool> = arg(a, 1);
            let fields = (a[1] != Bson::Null).then_some(&fields);
            some(get_board_detail(&arg(a, 0), fields).await)
        }
        "GetBoardBidsByClsID" => {
            let start: String = arg(a, 1);
            let get = get_board_bids_by_cls_id(arg(a, 0), &start, arg(a, 2), arg(a, 3), arg(a, 4));
            some(get.await)
        }
        "GetBoardSummariesByClsID" => {
            let start: String = arg(a, 1);
            let (cls_id, is_asc) = (arg(a, 0), arg(a, 2));
            let get = get_board_summaries_by_cls_id(cls_id, &start, is_asc, arg(a, 3), arg(a, 4));
            some(get.await)
        }
        "GetBoardIDs" => {
            let start: String = arg(a, 0);
            some(get_board_ids(&start, arg(a, 1), arg(a, 2), arg(a, 3)).await)
        }
        "GetBoardID" => some(get_board_id(&arg::<String>(a, 0)).await),
        "GetBoardIDByPttbid" => some(get_board_id_by_pttbid(arg(a, 0)).await),
        "GetPopularBoardSummaries" => some(get_popular_board_summaries().await),
        "ResetBoardIsPopular" => none(reset_board_is_popular().await),
        "NewBoardSummary" => {
            let summary: bbs::BoardSummary = arg(a, 0);
            some(Ok(BoardSummary::new(&summary, arg(a, 1)).await))
        }
        "NewBoardDetail" => {
            let detail: bbs::BoardDetail = arg(a, 0);
            some(Ok(BoardDetail::new(&detail, arg(a, 1)).await))
        }
        "rustNewBoardSummaryFromPBBoard" => {
            let board = arg(a, 0);
            some(Ok(
                new_board_summary_from_plain_pb_board(&board, arg(a, 1)).await
            ))
        }
        "NewBoardSummaryFromPttWeb" => some(new_board_summary_from_ptt_web(
            &arg::<String>(a, 0),
            &arg::<String>(a, 1),
            &arg::<String>(a, 2),
            &arg::<String>(a, 3),
            arg(a, 4),
            arg(a, 5),
            arg(a, 6),
            arg(a, 7),
            arg(a, 8),
            arg(a, 9),
        )),
        name => panic!("unknown call: {name}"),
    }
}

async fn run_user(name: &str, a: &Arguments) -> Result<Vec<Bson>> {
    match name {
        "NewUserDetail" => {
            let user: bbs::Userec = arg(a, 0);
            some(Ok(UserDetail::new(&user, arg(a, 1))))
        }
        "NewUserDetailGuest" => some(Ok(UserDetail::new_guest(arg(a, 0)))),
        "UpdateUserDetail" => none(update_user_detail(&arg(a, 0)).await),
        "CreateUsername" => {
            none(create_username(&arg(a, 0), &arg::<String>(a, 1), arg(a, 2)).await)
        }
        "UpdateUserIsGovernmentID" => {
            none(update_user_is_government_id(&arg(a, 0), arg(a, 1), arg(a, 2)).await)
        }
        "SetUserIsGovernmentIDOver18" => {
            none(set_user_is_government_id_over18(&arg(a, 0), arg(a, 1)).await)
        }
        "UpdateUserPosttime" => none(update_user_posttime(&arg(a, 0), arg(a, 1)).await),
        "GetUserDetailByUserID" => some(get_user_detail_by_user_id(&arg(a, 0)).await),
        "GetUserInfoSummary" => some(get_user_info_summary(&arg(a, 0)).await),
        "GetUserNameInfo" => some(get_user_name_info(&arg(a, 0)).await),
        "GetUserNewInfo" => some(get_user_new_info(&arg(a, 0)).await),
        "GetUserPermInfo" => some(get_user_perm_info(&arg(a, 0)).await),
        "GetUserProfile" => some(get_user_profile(&arg(a, 0)).await),
        "GetUserUsernameByUserID" => some(get_user_username_by_user_id(&arg(a, 0)).await),
        "GetUserDetailByUsername" => some(get_user_detail_by_username(&arg::<String>(a, 0)).await),
        "GetUserUsernameByUsername" => {
            some(get_user_username_by_username(&arg::<String>(a, 0)).await)
        }
        "GetUserUsernameOver18ByUsername" => {
            some(get_user_username_over18_by_username(&arg::<String>(a, 0)).await)
        }

        "UpdateUserReadBoard" => none(update_user_read_board(&arg(a, 0)).await),
        "UpdateUserReadBoards" => {
            let boards: Slice<UserReadBoard> = arg(a, 0);
            none(update_user_read_boards(&boards, arg(a, 1)).await)
        }
        "FindUserReadBoards" => some(find_user_read_boards(&arg(a, 0), &arg(a, 1)).await),
        "FindUserBoards" => some(find_user_boards(&arg(a, 0), &arg(a, 1)).await),
        "FindUserBoard" => some(find_user_board(&arg(a, 0), &arg(a, 1)).await),
        "UpdateUserReadArticle" => none(update_user_read_article(&mut arg(a, 0)).await),
        "UpdateUserReadArticles" => {
            let mut articles: Slice<UserReadArticle> = arg(a, 0);
            none(update_user_read_articles(&mut articles, arg(a, 1)).await)
        }
        "FindUserReadArticles" => {
            some(find_user_read_articles(&arg(a, 0), &arg(a, 1), &arg(a, 2)).await)
        }
        "FindUserReadArticlesByBoardArticleIDs" => {
            some(find_user_read_articles_by_board_article_ids(&arg(a, 0), &arg(a, 1)).await)
        }

        "UpdateUserVisit" => none(update_user_visit(&arg(a, 0)).await),
        "CalculateAllUserVisitCounts" => some(calculate_all_user_visit_counts().await),
        "SetUserVisitCount" => none(set_user_visit_count(arg(a, 0)).await),
        "GetUserVisitCount" => some(Ok(get_user_visit_count().await)),
        name if name.contains("Email") => run_email(name, a).await,
        name => panic!("unknown call: {name}"),
    }
}

async fn run_email(name: &str, a: &Arguments) -> Result<Vec<Bson>> {
    let email = |i| arg::<String>(a, i);
    match name {
        "CreateUserEmail" => {
            none(create_user_email(&arg(a, 0), &email(1), arg(a, 2), arg(a, 3)).await)
        }
        "UpdateUserEmailIsDefault" => {
            none(update_user_email_is_default(&arg(a, 0), &email(1), arg(a, 2), arg(a, 3)).await)
        }
        "GetUserEmailByUserID" => some(get_user_email_by_user_id(&arg(a, 0)).await),
        "GetUserEmailByEmail" => some(get_user_email_by_email(&email(0)).await),
        "CreateUserIDEmail" => none(create_user_id_email(&arg(a, 0), &email(1), arg(a, 2)).await),
        "UpdateUserIDEmailIsSet" => {
            none(update_user_id_email_is_set(&arg(a, 0), &email(1), arg(a, 2), arg(a, 3)).await)
        }
        "GetUserIDEmailByUserID" => some(get_user_id_email_by_user_id(&arg(a, 0), arg(a, 1)).await),
        "GetUserIDEmailByEmail" => some(get_user_id_email_by_email(&email(0), arg(a, 1)).await),
        name => panic!("unknown call: {name}"),
    }
}

async fn run_favorites(name: &str, a: &Arguments) -> Result<Vec<Bson>> {
    match name {
        "SetLevelIdx" => some(Ok(set_level_idx(&arg(a, 0), arg(a, 1)))),
        "SortUserFavoritesByFavIdx" => {
            let mut favorites: Slice<UserFavorites> = arg(a, 0);
            sort_user_favorites_by_fav_idx(&mut favorites, arg(a, 1));
            some(Ok(favorites))
        }
        "rustFavToUserFavorites" => {
            let f = arg(a, 0);
            let (meta, favorites, f) =
                plain_fav_to_user_favorites(&f, &arg(a, 1), arg(a, 2), arg(a, 3), arg(a, 4));
            Ok(vec![bson(meta), bson(favorites), bson(f)])
        }
        "rustUserFavoritesToFav" => {
            let (f, favorites, error) =
                user_favorites_to_plain_fav(&arg(a, 0), arg(a, 1), arg(a, 2));
            Ok(vec![bson(f), bson(favorites), bson(error)])
        }
        "UpdateUserFavorites" => {
            let (user_id, favorites) = (arg(a, 0), arg::<Slice<UserFavorites>>(a, 2));
            let update =
                update_user_favorites(&user_id, arg(a, 1), &favorites, arg(a, 3), arg(a, 4));
            none(update.await)
        }
        "GetAllUserFavorites" => {
            some(get_all_user_favorites(&arg(a, 0), arg(a, 1), arg(a, 2)).await)
        }
        "GetUserFavorites" => {
            let (user_id, level_idx) = (arg(a, 0), arg(a, 2));
            let get = get_user_favorites(
                &user_id,
                arg(a, 1),
                &level_idx,
                arg(a, 3),
                arg(a, 4),
                arg(a, 5),
                arg(a, 6),
            );
            some(get.await)
        }
        "GetUserFavoriteIDsByPttbids" => {
            let (user_id, pttbids) = (arg(a, 0), arg(a, 2));
            let get = get_user_favorite_ids_by_pttbids(&user_id, arg(a, 1), &pttbids, arg(a, 3));
            some(get.await)
        }
        "UpdateUserFavoritesMeta" => none(update_user_favorites_meta(&arg(a, 0)).await),
        "GetUserFavoritesMeta" => some(get_user_favorites_meta(&arg(a, 0)).await),
        "GetUserFavoritesMetaSummary" => some(get_user_favorites_meta_summary(&arg(a, 0)).await),
        name => panic!("unknown call: {name}"),
    }
}
