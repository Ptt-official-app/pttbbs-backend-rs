use crate::pttbbs::api::{DeleteArticlesParams, DeleteArticlesResult};

pub fn delete_articles(params: &DeleteArticlesParams) -> DeleteArticlesResult {
    DeleteArticlesResult {
        article_ids: params.article_ids.clone(),
    }
}
