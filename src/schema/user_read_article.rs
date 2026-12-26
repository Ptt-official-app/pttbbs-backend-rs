use super::utils::create_missing;
use super::*;
use crate::db::UpdatePair;
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::{ArticleID, BBoardID, UUserID};
use crate::types::{BoardArticleID, NanoTS, to_board_article_id};
use crate::{bson_m, go_struct};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct UserReadArticle {
        pub user_id: UUserID => UserID bson: "user_id";
        pub board_id: BBoardID => BoardID bson: "bid";
        pub article_id: ArticleID => ArticleID bson: "aid";
        pub board_article_id: BoardArticleID => BoardArticleID bson: "baid";
        pub read_update_nano_ts: NanoTS => ReadUpdateNanoTS bson: "update_nano_ts";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct UserReadArticleQuery {
        pub user_id: UUserID => UserID bson: "user_id";
        pub board_id: BBoardID => BoardID bson: "bid";
        pub article_id: ArticleID => ArticleID bson: "aid";
    }
}

impl UserReadArticle {
    fn ensure_board_article_id(&mut self) {
        self.board_article_id = to_board_article_id(&self.board_id, &self.article_id);
    }
}

/// Also sets the board-article-id of `user_read_article`.
pub async fn update_user_read_article(user_read_article: &mut UserReadArticle) -> Result<()> {
    user_read_article.ensure_board_article_id();

    let query = bson_m! {
        USER_ARTICLE_USER_ID_B => user_read_article.user_id,
        USER_ARTICLE_BOARD_ID_B => user_read_article.board_id,
        USER_ARTICLE_ARTICLE_ID_B => user_read_article.article_id,
    };
    let user_article_c = USER_ARTICLE_C.get();
    let r = user_article_c
        .create_only(&query, user_read_article)
        .await?;
    if r.upserted_count == 1 {
        return Ok(());
    }

    let older = query.with(
        USER_ARTICLE_READ_UPDATE_NANO_TS_B,
        &bson_m! { "$lt" => user_read_article.read_update_nano_ts },
    );
    user_article_c
        .update_one_only(&older, user_read_article)
        .await?;
    Ok(())
}

/// Also sets the board-article-id of each article.
pub async fn update_user_read_articles(
    user_read_articles: &mut [UserReadArticle],
    update_nano_ts: NanoTS,
) -> Result<()> {
    if user_read_articles.is_empty() {
        return Ok(());
    }

    for each in user_read_articles.iter_mut() {
        each.ensure_board_article_id();
    }

    let collection = USER_ARTICLE_C.get();
    let existing = create_missing(&collection, user_read_articles, |each| {
        UserReadArticleQuery {
            user_id: each.user_id.clone(),
            board_id: each.board_id.clone(),
            article_id: each.article_id.clone(),
        }
    })
    .await?;
    if existing.is_empty() {
        return Ok(());
    }

    let updates: Vec<UpdatePair> = existing
        .into_iter()
        .map(|each| {
            let older = bson_m! {
                USER_ARTICLE_USER_ID_B => each.user_id,
                USER_ARTICLE_BOARD_ID_B => each.board_id,
                USER_ARTICLE_ARTICLE_ID_B => each.article_id,
                USER_ARTICLE_READ_UPDATE_NANO_TS_B => bson_m! { "$lt" => update_nano_ts },
            };
            UpdatePair::new(&older, each)
        })
        .collect();
    collection.bulk_update_one_only(&updates).await?;
    Ok(())
}

pub async fn find_user_read_articles(
    user_id: &UUserID,
    board_id: &BBoardID,
    article_ids: &Slice<ArticleID>,
) -> Result<Slice<UserReadArticle>> {
    let query = bson_m! {
        USER_ARTICLE_USER_ID_B => *user_id,
        USER_ARTICLE_BOARD_ID_B => *board_id,
        USER_ARTICLE_ARTICLE_ID_B => bson_m! { "$in" => *article_ids },
    };
    USER_ARTICLE_C.get().find(&query, 0, None, None).await
}

pub async fn find_user_read_articles_by_board_article_ids(
    user_id: &UUserID,
    board_article_ids: &Slice<BoardArticleID>,
) -> Result<Slice<UserReadArticle>> {
    let query = bson_m! {
        USER_ARTICLE_USER_ID_B => *user_id,
        USER_ARTICLE_BOARD_ARTICLE_ID_B => bson_m! { "$in" => *board_article_ids },
    };
    USER_ARTICLE_C.get().find(&query, 0, None, None).await
}
