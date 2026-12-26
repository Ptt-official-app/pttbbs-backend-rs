//! When the loops start their rounds, and when they end.

use std::any::Any;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use serde::Deserialize;
use tokio::sync::watch;
use tokio::task::{spawn_blocking, yield_now};
use tokio::time::{advance, timeout};

use super::testinit::*;
use super::*;
use crate::api::{BRDNAME_BLACK_LIST_MAP, BRDNAME_WHITE_LIST_MAP};
use crate::gocompat;
use crate::gocompat::error::Result;
use crate::mand::{ArticleReply, ArticleRequest, ListReply, ListRequest, ManService, replace_cli};
use crate::pttbbs::api::{LoadFullClassBoardsResult, LoadGeneralBoardDetailsResult};
use crate::pttbbs::ptttype::Bid;
use crate::testutil::{block_on, fixture, mongo_database};
use crate::types::{
    BRDNAME_BLACK_LIST_MAP_FILENAME, BRDNAME_WHITE_LIST_MAP_FILENAME, PTTWEB_HOTBOARD_URL,
    SLEEP_RETRY_LOAD_ARTICLE_DETAILS_TS_DURATION, SLEEP_RETRY_LOAD_GENERAL_ARTICLES_TS_DURATION,
    SLEEP_RETRY_LOAD_POPULAR_BOARDS_TS_DURATION,
};
use crate::utils::grpc::Reply;
use crate::utils::replace_backend;

pub(super) type Start = fn(ShutdownSignal) -> Pin<Box<dyn Future<Output = Result<()>> + Send>>;

pub(super) const GENERAL_BOARDS: (&str, Start) = ("RetryLoadGeneralBoards", |ctx| {
    Box::pin(retry_load_general_boards(ctx))
});
pub(super) const FULL_CLASS_BOARDS: (&str, Start) = ("RetryLoadFullClassBoards", |ctx| {
    Box::pin(retry_load_full_class_boards(ctx))
});
pub(super) const USER_VISIT: (&str, Start) = ("RetryCalculateUserVisit", |ctx| {
    Box::pin(retry_calculate_user_visit(ctx))
});
pub(super) const GENERAL_ARTICLES: (&str, Start) = ("RetryLoadGeneralArticles", |ctx| {
    Box::pin(retry_load_general_articles(ctx))
});
pub(super) const ARTICLE_DETAILS: (&str, Start) = ("RetryLoadArticleDetails", |ctx| {
    Box::pin(retry_load_article_details(ctx))
});
pub(super) const MAN_ARTICLES: (&str, Start) = ("RetryLoadManArticles", |ctx| {
    Box::pin(retry_load_man_articles(ctx))
});
pub(super) const MAN_ARTICLE_DETAILS: (&str, Start) = ("RetryLoadManArticleDetails", |ctx| {
    Box::pin(retry_load_man_article_details(ctx))
});
pub(super) const POPULAR_BOARDS: (&str, Start) = ("RetryLoadPopularBoards", |ctx| {
    Box::pin(retry_load_popular_boards(ctx))
});

/// Runs `test` with a clock that only `advance` moves, and with the log of its tasks.
fn with_stopped_clock(test: impl AsyncFnOnce(&Log)) {
    // The connections have to belong to the runtime of the other tests.
    block_on(calculate_user_visit());
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let log = Log::default();
    log.record(|| {
        runtime.block_on(async {
            tokio::time::pause();
            // The clock moves by itself while everything waits for the database, but not as long as
            // there is a blocking task.
            let (_end, ended) = std::sync::mpsc::channel::<()>();
            spawn_blocking(move || ended.recv());
            test(&log).await;
        })
    });
}

/// Lets the other tasks run until they wait for the clock.
async fn settle() {
    for _ in 0..20 {
        yield_now().await;
    }
}

struct Rounds<'a> {
    log: &'a Log,
    name: &'static str,
}

impl Rounds<'_> {
    fn ended(&self) -> usize {
        self.log.count(&format!("{}: to sleep", self.name))
    }

    fn started(&self) -> usize {
        self.log.count(&format!("{}: to ", self.name)) - self.ended()
    }

    async fn wait_for_end(&self, number: usize) {
        for _ in 0..5000 {
            settle().await;
            if self.ended() == number {
                return;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("{}: round {number} does not end", self.name);
    }
}

const NEARLY: Duration = Duration::from_secs(1);

/// The loop starts two rounds at the right times, and ends in the sleep after the second one.
async fn assert_starts_rounds(log: &Log, each: (&'static str, Start), first: u64, interval: u64) {
    let (name, start) = each;
    let rounds = Rounds { log, name };
    let (cancel, ctx) = watch::channel(false);
    let running = tokio::spawn(start(ctx));
    settle().await;
    if first > 0 {
        advance(Duration::from_secs(first) - NEARLY).await;
        settle().await;
        assert_eq!(rounds.started(), 0, "{name} starts too early");
        advance(NEARLY * 2).await;
    }
    rounds.wait_for_end(1).await;

    advance(Duration::from_secs(interval) - NEARLY).await;
    settle().await;
    assert_eq!(rounds.started(), 1, "{name} starts again too early");
    advance(NEARLY * 2).await;
    rounds.wait_for_end(2).await;
    assert_eq!(rounds.started(), 2, "{name}");
    assert!(!running.is_finished(), "{name}");

    if name == FULL_CLASS_BOARDS.0 {
        running.abort();
        return;
    }
    cancel.send_replace(true);
    settle().await;
    assert!(running.is_finished(), "{name} does not end");
    assert_eq!(running.await.unwrap(), Ok(()));
}

#[test]
fn the_rounds_start_as_often_as_in_go() {
    let _state = setup_test();
    SLEEP_RETRY_LOAD_GENERAL_ARTICLES_TS_DURATION.set(gocompat::Duration::from_secs(1100));
    SLEEP_RETRY_LOAD_ARTICLE_DETAILS_TS_DURATION.set(gocompat::Duration::from_secs(1200));
    SLEEP_RETRY_LOAD_POPULAR_BOARDS_TS_DURATION.set(gocompat::Duration::from_secs(1300));
    PTTWEB_HOTBOARD_URL.set("http://127.0.0.1:1/".into());
    with_stopped_clock(async |log| {
        assert_starts_rounds(log, GENERAL_BOARDS, 0, 60).await;
        assert_starts_rounds(log, FULL_CLASS_BOARDS, 0, 3600).await;
        assert_starts_rounds(log, USER_VISIT, 0, 600).await;
        assert_starts_rounds(log, GENERAL_ARTICLES, 10, 1100).await;
        assert_starts_rounds(log, ARTICLE_DETAILS, 20, 1200).await;
        assert_starts_rounds(log, MAN_ARTICLES, 0, 60).await;
        assert_starts_rounds(log, MAN_ARTICLE_DETAILS, 0, 60).await;
        assert_starts_rounds(log, POPULAR_BOARDS, 5, 1300).await;

        for (loop_name, seconds) in [
            (GENERAL_ARTICLES.0, 1100),
            (ARTICLE_DETAILS.0, 1200),
            (POPULAR_BOARDS.0, 1300),
        ] {
            let line = format!("{loop_name}: to sleep {seconds} seconds");
            assert_eq!(log.count(&line), 2, "{line}");
        }
    });
    SLEEP_RETRY_LOAD_GENERAL_ARTICLES_TS_DURATION.reset();
    SLEEP_RETRY_LOAD_ARTICLE_DETAILS_TS_DURATION.reset();
    SLEEP_RETRY_LOAD_POPULAR_BOARDS_TS_DURATION.reset();
    PTTWEB_HOTBOARD_URL.reset();
}

#[test]
fn a_loop_ends_without_a_round_when_it_is_already_done() {
    let _state = setup_test();
    let loops = [
        GENERAL_BOARDS,
        FULL_CLASS_BOARDS,
        USER_VISIT,
        GENERAL_ARTICLES,
        ARTICLE_DETAILS,
        MAN_ARTICLES,
        MAN_ARTICLE_DETAILS,
        POPULAR_BOARDS,
    ];
    with_stopped_clock(async |log| {
        for (name, start) in loops {
            let (sender, dropped) = watch::channel(false);
            drop(sender);
            let (_sender, done) = watch::channel(true);
            for ctx in [dropped, done] {
                let running = tokio::spawn(start(ctx));
                settle().await;
                assert!(running.is_finished(), "{name}");
                assert_eq!(running.await.unwrap(), Ok(()));
                assert_eq!(Rounds { log, name }.started(), 0, "{name}");
            }
        }
    });
}

#[test]
fn loading_the_full_class_boards_only_ends_after_its_sleep() {
    let _state = setup_test();
    with_stopped_clock(async |log| {
        let (name, start) = FULL_CLASS_BOARDS;
        let rounds = Rounds { log, name };
        let (cancel, ctx) = watch::channel(false);
        let running = tokio::spawn(start(ctx));
        rounds.wait_for_end(1).await;
        cancel.send_replace(true);
        advance(Duration::from_secs(3600) - NEARLY).await;
        settle().await;
        assert!(!running.is_finished());

        advance(NEARLY * 2).await;
        settle().await;
        assert!(running.is_finished());
        assert_eq!(running.await.unwrap(), Ok(()));
        assert_eq!(rounds.started(), 1);
    });
}

#[test]
fn a_round_goes_on_to_its_end_after_the_loop_is_done() {
    let _state = setup_test();
    for (name, start) in [GENERAL_BOARDS, FULL_CLASS_BOARDS] {
        let (cancel, ctx) = watch::channel(false);
        let n_pages = Arc::new(AtomicUsize::new(0));
        let _backend = replace_backend(Arc::new({
            let n_pages = n_pages.clone();
            move |_: &str, _: &dyn Any, result: &mut dyn Any| {
                cancel.send_replace(true);
                let is_last = n_pages.fetch_add(1, Ordering::SeqCst) == 2;
                if let Some(result) = result.downcast_mut() {
                    *result = Some(LoadGeneralBoardDetailsResult {
                        next_idx: if is_last { "" } else { "next" }.into(),
                        ..Default::default()
                    });
                }
                if let Some(result) = result.downcast_mut() {
                    *result = Some(LoadFullClassBoardsResult {
                        next_bid: Bid(if is_last { 0 } else { 5 }),
                        ..Default::default()
                    });
                }
                (200, Ok(()))
            }
        }));
        let ended = block_on(async { timeout(Duration::from_secs(5), start(ctx)).await });
        assert_eq!(ended.expect(name), Ok(()));
        assert_eq!(n_pages.load(Ordering::SeqCst), 3, "{name}");
    }
}

#[test]
fn a_panic_ends_the_loops_that_do_not_recover() {
    let _state = setup_test();
    block_on(seed_who_am_i_board());
    let backend = |_: &str, _: &dyn Any, _: &mut dyn Any| -> (isize, Result<()>) { panic!("null") };
    let _backend = replace_backend(Arc::new(backend));
    with_stopped_clock(async |_| {
        for (name, start) in [GENERAL_BOARDS, FULL_CLASS_BOARDS, GENERAL_ARTICLES] {
            let (_cancel, ctx) = watch::channel(false);
            let running = tokio::spawn(start(ctx));
            settle().await;
            advance(Duration::from_secs(11)).await;
            let ended = running.await;
            assert!(ended.is_err_and(|e| e.is_panic()), "{name}");
        }
    });
}

struct PanickingMan;

impl ManService for PanickingMan {
    fn list(&self, _: ListRequest, _: Option<Duration>) -> Reply<'_, ListReply> {
        panic!("list")
    }

    fn article(&self, _: ArticleRequest, _: Option<Duration>) -> Reply<'_, ArticleReply> {
        panic!("article")
    }
}

#[test]
fn a_panic_only_ends_the_round_of_the_loops_for_the_digests() {
    let _state = setup_test();
    let _cli = replace_cli(Arc::new(PanickingMan));
    block_on(async {
        seed_who_am_i_board().await;
        let article = mongodb::bson::doc! { "bid": WHO_AM_I, "level_idx": "", "aid": "M.1.A.001" };
        let articles = mongo_database().await.collection("man_article");
        articles.insert_one(article).await.unwrap();
    });
    with_stopped_clock(async |log| {
        assert_starts_rounds(log, MAN_ARTICLES, 0, 60).await;
        assert_starts_rounds(log, MAN_ARTICLE_DETAILS, 0, 60).await;
        assert_eq!(log.count("RetryLoadManArticles: Recovered r: list"), 2);
        let recovered = "RetryLoadManArticleDetails: Recovered r: article";
        assert_eq!(log.count(recovered), 2);
    });
}

/// The files of the lists of boards, for as long as this exists. An empty list has no file.
struct ListFiles {
    directory: PathBuf,
}

impl ListFiles {
    fn new(white_list: &str, black_list: &str) -> Self {
        let directory = std::env::temp_dir().join(format!("pttbbs-lists-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let lists = [
            ("white", white_list, &BRDNAME_WHITE_LIST_MAP_FILENAME),
            ("black", black_list, &BRDNAME_BLACK_LIST_MAP_FILENAME),
        ];
        for (name, content, filename) in lists {
            let path = directory.join(name);
            if !content.is_empty() {
                std::fs::write(&path, content).unwrap();
            }
            filename.set(path.to_str().unwrap().to_string());
        }
        ListFiles { directory }
    }
}

impl Drop for ListFiles {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.directory);
        BRDNAME_WHITE_LIST_MAP_FILENAME.reset();
        BRDNAME_BLACK_LIST_MAP_FILENAME.reset();
    }
}

/// Runs the first round, and stops the loop in the sleep after it.
async fn load_popular_boards_once(log: &Log) {
    let (name, start) = POPULAR_BOARDS;
    let (_cancel, ctx) = watch::channel(false);
    let running = tokio::spawn(start(ctx));
    settle().await;
    advance(Duration::from_secs(6)).await;
    Rounds { log, name }.wait_for_end(1).await;
    running.abort();
}

#[test]
fn the_lists_of_boards_are_read_before_the_popular_boards_are_loaded() {
    let _state = setup_test();
    PTTWEB_HOTBOARD_URL.set("http://127.0.0.1:1/".into());
    let _files = ListFiles::new("a: 1\n", "b: true\nc: true\n");

    with_stopped_clock(async |log| {
        assert!(BRDNAME_WHITE_LIST_MAP.get().unwrap_or_default().is_empty());
        load_popular_boards_once(log).await;
    });
    let n_boards = [
        BRDNAME_WHITE_LIST_MAP.get().unwrap().len(),
        BRDNAME_BLACK_LIST_MAP.get().unwrap().len(),
    ];
    assert_eq!(n_boards, [1, 2]);
    PTTWEB_HOTBOARD_URL.reset();
}

/// `rustLoopLog`
#[derive(Deserialize)]
struct LoopLog {
    white_list: String,
    black_list: String,
    interval: i64,
    logs: Vec<String>,
}

#[test]
fn the_log_of_a_loop_is_like_go() {
    let _state = setup_test();
    PTTWEB_HOTBOARD_URL.set("http://127.0.0.1:1/".into());
    let cases: Vec<LoopLog> = fixture::json("cron/loop_logs.json");
    for case in cases {
        let files = ListFiles::new(&case.white_list, &case.black_list);
        SLEEP_RETRY_LOAD_POPULAR_BOARDS_TS_DURATION.set(gocompat::Duration(case.interval));
        with_stopped_clock(async |log| {
            load_popular_boards_once(log).await;
            let directory = files.directory.to_str().unwrap();
            let lines = log.take_lines().into_iter();
            let lines = lines.map(|line| line.replace(directory, "{directory}"));
            let lines = lines.filter(|line| line.starts_with("Retry"));
            assert_eq!(lines.collect::<Vec<_>>(), case.logs);
        });
    }
    SLEEP_RETRY_LOAD_POPULAR_BOARDS_TS_DURATION.reset();
    PTTWEB_HOTBOARD_URL.reset();
}
