//! What the tests of the jobs share.

use std::io::Write;
use std::sync::{Arc, Mutex};

pub use crate::api::testinit::setup_test;

use crate::api::deserialize_boards_and_update_db;
use crate::pttbbs::bbs::{ArticleID, BBoardID, BoardSummary};
use crate::pttbbs::ptttype::{Bid, NBRD_BOARD};
use crate::schema::{ArticleDetailSummary, get_article_detail_summary};
use crate::types::now_nano_ts;

pub const WHO_AM_I: &str = "10_WhoAmI";

pub fn who_am_i() -> BBoardID {
    WHO_AM_I.into()
}

/// `seedWhoAmIBoard`: the only board the mocks of go-pttbbs and mand have articles for.
pub async fn seed_who_am_i_board() {
    let board = BoardSummary {
        gid: Bid(5),
        bid: Bid(10),
        bboard_id: who_am_i(),
        stat_attr: NBRD_BOARD,
        brdname: "WhoAmI".into(),
        idx_by_name: "WhoAmI".into(),
        idx_by_class: "vFSt-Q@WhoAmI".into(),
        ..Default::default()
    };
    deserialize_boards_and_update_db(&[Some(board)], now_nano_ts())
        .await
        .unwrap();
}

pub async fn stored_article(article_id: &str) -> ArticleDetailSummary {
    let article_id = ArticleID::from(article_id);
    let article = get_article_detail_summary(&who_am_i(), &article_id).await;
    article.unwrap().expect("the article is stored")
}

/// What is logged on a thread.
#[derive(Clone, Default)]
pub struct Log(Arc<Mutex<Vec<u8>>>);

impl Write for Log {
    fn write(&mut self, text: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend(text);
        Ok(text.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Log {
    /// `block_on` runs its future on this thread, but not the tasks that it spawns.
    pub fn record(&self, run: impl FnOnce()) {
        let writer = self.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_ansi(false)
            .without_time()
            .with_level(false)
            .with_target(false)
            .with_writer(move || writer.clone());
        tracing::subscriber::with_default(subscriber.finish(), run);
    }

    /// The lines since the last call.
    pub fn take_lines(&self) -> Vec<String> {
        let log = std::mem::take(&mut *self.0.lock().unwrap());
        let log = String::from_utf8(log).unwrap();
        log.lines().map(str::to_string).collect()
    }

    pub fn count(&self, start: &str) -> usize {
        let log = String::from_utf8(self.0.lock().unwrap().clone()).unwrap();
        log.lines().filter(|line| line.starts_with(start)).count()
    }
}
