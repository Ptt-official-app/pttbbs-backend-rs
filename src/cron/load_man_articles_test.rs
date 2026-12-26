use std::sync::Arc;
use std::time::Duration;

use super::testinit::*;
use super::*;
use crate::go_test;
use crate::gocompat::error::Error;
use crate::mand::{
    ArticleReply, ArticleRequest, Entry, ListReply, ListRequest, ManService, replace_cli,
};
use crate::schema::get_man_article_detail_summaries;
use crate::testutil::block_on;
use crate::types::EXPIRE_HTTP_REQUEST_TS;
use crate::utils::grpc::Reply;

/// `hangingManClient` blocks `list` until the request context is done.
struct HangingManClient;

impl ManService for HangingManClient {
    fn list(&self, _: ListRequest, timeout: Option<Duration>) -> Reply<'_, ListReply> {
        Box::pin(async move {
            match timeout {
                Some(timeout) => tokio::time::sleep(timeout).await,
                None => std::future::pending().await,
            }
            Err(Error::new("context deadline exceeded"))
        })
    }

    fn article(&self, _: ArticleRequest, _: Option<Duration>) -> Reply<'_, ArticleReply> {
        unreachable!()
    }
}

#[test]
fn test_load_man_articles_core_list_timeout() {
    let _t = go_test!("Test_loadManArticlesCore_listTimeout");
    let _state = setup_test();
    let _cli = replace_cli(Arc::new(HangingManClient));
    EXPIRE_HTTP_REQUEST_TS.set(1);
    let got = block_on(async {
        let (board_id, root) = (who_am_i(), "".into());
        let load = load_man_articles_core(&board_id, &root);
        tokio::time::timeout(Duration::from_secs(5), load).await
    });
    EXPIRE_HTTP_REQUEST_TS.reset();
    let error = got.expect("list() has a deadline").unwrap_err();
    assert_eq!(error, Error::new("context deadline exceeded"));
}

#[test]
fn test_load_man_articles_stores_man_articles_of_every_board() {
    let _t = go_test!("TestLoadManArticles_storesManArticlesOfEveryBoard");
    let _state = setup_test();
    block_on(async {
        seed_who_am_i_board().await;

        load_man_articles().await.unwrap();

        let got = get_man_article_detail_summaries(&who_am_i(), &"".into()).await;
        assert_eq!(got.unwrap().len(), 9);
    });
}

/// Each directory has one other directory in it, down to [`DEPTH`].
struct DeepManClient;

const DEPTH: usize = 1000;

impl ManService for DeepManClient {
    fn list(&self, request: ListRequest, _: Option<Duration>) -> Reply<'_, ListReply> {
        let depth: usize = request.path.trim_start_matches('D').parse().unwrap_or(0);
        let entries = (depth < DEPTH).then(|| Entry {
            board_name: request.board_name,
            path: format!("D{}", depth + 1),
            title: "a directory".into(),
            is_dir: true,
        });
        Box::pin(async {
            Ok(ListReply {
                is_success: true,
                entries: entries.into_iter().collect(),
            })
        })
    }

    fn article(&self, _: ArticleRequest, _: Option<Duration>) -> Reply<'_, ArticleReply> {
        unreachable!()
    }
}

#[test]
fn a_deep_digest_does_not_overflow_the_stack() {
    let _state = setup_test();
    let _cli = replace_cli(Arc::new(DeepManClient));
    let loaded = block_on(async {
        // In a task, which has less stack than a test.
        let load = async {
            let count = load_man_articles_core(&who_am_i(), &"".into()).await?;
            load_man_article_details_of_board(&who_am_i(), &"".into()).await?;
            Ok::<_, Error>(count)
        };
        tokio::spawn(load).await
    });
    assert_eq!(loaded.unwrap(), Ok(DEPTH));
}
