//! Compares what the handlers that read articles answer with what `tools/export-fixtures api` has
//! recorded.

use std::collections::BTreeSet;
use std::sync::Arc;

use axum::routing::{MethodRouter, get};

use super::testinit::{TestRequest, enable_all_guest_mode, log_in, setup_test, use_provider};
use super::*;
use crate::gocompat::{Map, Slice};
use crate::schema::{
    ARTICLE_C, Article, BOARD_C, Board, COMMENT_C, CONTENT_BLOCK_C, Comment, ContentBlock,
    MAN_ARTICLE_C, MAN_CONTENT_BLOCK_C, ManArticle, USER_ARTICLE_C, USER_BOARD_C, USER_C,
    UserArticle, UserBoard, UserDetail,
};
use crate::testutil::block_on;
use crate::testutil::fixture::bson_var;
use crate::types::NanoTS;
use crate::{bson_m, go_struct};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct ArticleDB {
        pub boards: Slice<Board> => Boards bson:"boards";
        pub users: Slice<UserDetail> => Users bson:"users";
        pub user_boards: Slice<UserBoard> => UserBoards bson:"user_boards";
        pub articles: Slice<Article> => Articles bson:"articles";
        pub blocks: Slice<ContentBlock> => Blocks bson:"blocks";
        pub comments: Slice<Comment> => Comments bson:"comments";
        pub user_articles: Slice<UserArticle> => UserArticles bson:"user_articles";
        pub man_articles: Slice<ManArticle> => ManArticles bson:"man_articles";
        pub man_blocks: Slice<ContentBlock> => ManBlocks bson:"man_blocks";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct ArticleCase {
        pub handler: String => Handler bson:"handler";
        pub user: String => User bson:"user";
        pub is_over18: bool => IsOver18 bson:"over18";
        pub is_guests: bool => IsGuests bson:"all_guest";
        pub target: String => Target bson:"target";
        pub status: isize => Status bson:"status";
        pub body: String => Body bson:"body";
        pub reads: Slice<String> => Reads bson:"reads";
    }
}

/// `rustArticleRoutes`
fn route(handler: &str) -> (&'static str, MethodRouter) {
    match handler {
        "articles" => (LOAD_GENERAL_ARTICLES_R, get(load_general_articles_wrapper)),
        "bottom" => (LOAD_BOTTOM_ARTICLES_R, get(load_bottom_articles_wrapper)),
        "detail" => (GET_ARTICLE_R, get(get_article_detail_wrapper)),
        "blocks" => (GET_ARTICLE_BLOCKS_R, get(get_article_blocks_wrapper)),
        "comments" => (LOAD_ARTICLE_COMMENTS_R, get(load_article_comments_wrapper)),
        "manuals" => (LOAD_MAN_ARTICLES_R, get(load_man_articles_wrapper)),
        "manual" => (GET_MAN_ARTICLE_R, get(get_man_article_detail_wrapper)),
        "manual blocks" => (
            GET_MAN_ARTICLE_BLOCKS_R,
            get(get_man_article_blocks_wrapper),
        ),
        "user articles" => (LOAD_USER_ARTICLES_R, get(load_user_articles_wrapper)),
        "user comments" => (LOAD_USER_COMMENTS_R, get(load_user_comments_wrapper)),
        "popular" => (LOAD_POPULAR_ARTICLES_R, get(load_popular_articles_wrapper)),
        "guest articles" => (
            LOAD_GENERAL_ARTICLES_R,
            get(load_general_articles_all_guest_wrapper),
        ),
        "guest bottom" => (
            LOAD_BOTTOM_ARTICLES_R,
            get(load_bottom_articles_all_guest_wrapper),
        ),
        "guest detail" => (GET_ARTICLE_R, get(get_article_detail_all_guest_wrapper)),
        "guest blocks" => (
            GET_ARTICLE_BLOCKS_R,
            get(get_article_blocks_all_guest_wrapper),
        ),
        "guest comments" => (
            LOAD_ARTICLE_COMMENTS_R,
            get(load_article_comments_all_guest_wrapper),
        ),
        _ => panic!("{handler}"),
    }
}

impl ArticleDB {
    async fn store(&self) {
        for each in &self.boards {
            let query = bson_m! { "bid" => each.bboard_id };
            BOARD_C.get().update(&query, each).await.unwrap();
        }
        for each in &self.users {
            let query = bson_m! { "user_id" => each.user_id };
            USER_C.get().update(&query, each).await.unwrap();
        }
        for each in &self.articles {
            let query = bson_m! { "bid" => each.bboard_id, "aid" => each.article_id };
            ARTICLE_C.get().update(&query, each).await.unwrap();
        }
        for each in &self.comments {
            let query = bson_m! {
                "bid" => each.bboard_id,
                "aid" => each.article_id,
                "cid" => each.comment_id,
            };
            COMMENT_C.get().update(&query, each).await.unwrap();
        }
        for each in &self.man_articles {
            let query = bson_m! { "bid" => each.bboard_id, "aid" => each.article_id };
            MAN_ARTICLE_C.get().update(&query, each).await.unwrap();
        }
        for (collection, blocks) in [
            (CONTENT_BLOCK_C.get(), &self.blocks),
            (MAN_CONTENT_BLOCK_C.get(), &self.man_blocks),
        ] {
            for each in blocks {
                let query = bson_m! {
                    "bid" => each.bboard_id,
                    "aid" => each.article_id,
                    "Cid" => each.content_id,
                    "idx" => each.idx,
                };
                collection.update(&query, each).await.unwrap();
            }
        }
    }

    /// Stores the times of reading of a user again.
    async fn store_reads(&self, user_id: &str) {
        let of_user = bson_m! { "user_id" => user_id.to_string() };
        USER_BOARD_C.get().remove(&of_user).await.unwrap();
        USER_ARTICLE_C.get().remove(&of_user).await.unwrap();
        for each in self
            .user_boards
            .iter()
            .filter(|each| each.user_id.0 == user_id)
        {
            let query = bson_m! { "user_id" => each.user_id, "bid" => each.bboard_id };
            USER_BOARD_C.get().update(&query, each).await.unwrap();
        }
        for each in self
            .user_articles
            .iter()
            .filter(|each| each.user_id.0 == user_id)
        {
            let query = bson_m! {
                "user_id" => each.user_id,
                "bid" => each.board_id,
                "aid" => each.article_id,
            };
            USER_ARTICLE_C.get().update(&query, each).await.unwrap();
        }
    }

    fn reads(&self) -> BTreeSet<String> {
        read_texts(&self.user_boards, &self.user_articles)
            .into_iter()
            .collect()
    }
}

/// The times of reading that are not in `stored`.
async fn changed_reads(stored: &BTreeSet<String>) -> Vec<String> {
    let everything = bson_m! {};
    let user_boards: Slice<UserBoard> = USER_BOARD_C
        .get()
        .find(&everything, 0, None, None)
        .await
        .unwrap();
    let user_articles: Slice<UserArticle> = USER_ARTICLE_C
        .get()
        .find(&everything, 0, None, None)
        .await
        .unwrap();
    let mut changed = read_texts(&user_boards, &user_articles);
    changed.retain(|each| !stored.contains(each));
    changed
}

fn read_texts(user_boards: &[UserBoard], user_articles: &[UserArticle]) -> Vec<String> {
    let recent = NanoTS(1_750_000_000_000_000_000);
    let time = |read_at: NanoTS| match read_at > recent {
        true => "now".to_string(),
        false => read_at.0.to_string(),
    };
    let boards = user_boards.iter().map(|each| {
        let time = time(each.read_update_nano_ts);
        format!("{} {} {time}", each.user_id, each.bboard_id)
    });
    let articles = user_articles.iter().map(|each| {
        let time = time(each.read_update_nano_ts);
        let board_article_id = &each.board_article_id;
        format!(
            "{} {} {} {board_article_id} {time}",
            each.user_id, each.board_id, each.article_id
        )
    });
    boards.chain(articles).collect()
}

async fn respond(case: &ArticleCase, token: Option<&String>) -> (isize, String) {
    let mut request = TestRequest::new(axum::http::Method::GET, &case.target);
    if let Some(token) = token {
        request = request.user(token);
    }
    if case.is_over18 {
        request = request.header("Cookie", "over18=1");
    }
    let (route, handler) = route(&case.handler);
    // A panic only ends the task.
    match tokio::spawn(request.send(route, handler)).await {
        Ok(response) => (response.status.as_u16() as isize, response.body),
        Err(_) => (500, "panic".to_string()),
    }
}

#[test]
fn articles_are_read_as_in_go() {
    let _state = setup_test();
    let _provider = use_provider();
    let db: ArticleDB = bson_var("api/articles.bson", "db");
    let cases: Slice<ArticleCase> = bson_var("api/articles.bson", "cases");
    assert!(cases.len() > 800);
    block_on(async {
        db.store().await;
        db.store_reads("guest").await;
        let mut tokens = Map::default();
        for user in &db.users {
            db.store_reads(&user.username).await;
            tokens.insert(user.username.clone(), log_in(&user.username).await);
        }

        let stored_reads = db.reads();
        let mut all_guest_mode = None;
        let mut differences = Vec::new();
        for (idx, case) in cases.iter().enumerate() {
            if case.is_guests && all_guest_mode.is_none() {
                all_guest_mode = Some(enable_all_guest_mode());
                let white = [("white".to_string(), 1), ("missing".to_string(), 1)];
                let black = [("black".to_string(), true), ("popular".to_string(), false)];
                BRDNAME_WHITE_LIST_MAP.set(Some(Arc::new(white.into_iter().collect())));
                BRDNAME_BLACK_LIST_MAP.set(Some(Arc::new(black.into_iter().collect())));
            }
            let (status, body) = respond(case, tokens.get(&case.user)).await;
            let reads = changed_reads(&stored_reads).await;
            if let Some(changed) = reads.first() {
                db.store_reads(changed.split(' ').next().unwrap()).await;
            }
            let want = (case.status, &case.body, &case.reads[..]);
            if (status, &body, &reads[..]) != want {
                differences.push(format!(
                    "{idx} {} {} {}\n  got  {status} {body} {reads:?}\n  want {want:?}",
                    case.handler, case.user, case.target
                ));
            }
        }
        let shown: Vec<_> = differences.iter().take(10).cloned().collect();
        let number = differences.len();
        assert!(number == 0, "{number} differ:\n{}", shown.join("\n"));
    });
}
