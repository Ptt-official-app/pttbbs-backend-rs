use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Duration;

use scraper::{ElementRef, Html, Node};

use super::{
    BRDNAME_WHITE_LIST_MAP, Context, ERR_INVALID_BOARDNAME, ERR_INVALID_STATUS_CODE,
    IS_OVER_18_SUBSTRING, REFRESH_IS_OVER18_NANO_TS, is_black_listed,
};
use crate::configutil::Global;
use crate::gocompat::error::{Error, Result};
use crate::gocompat::gostring::decode_utf8;
use crate::gocompat::strconv::atoi;
use crate::lemmyutils::try_create_board;
use crate::pttbbs::api::{LOAD_BOARD_SUMMARY_R, LoadBoardSummaryParams, LoadBoardSummaryResult};
use crate::schema::{
    BoardSummary, get_board_lemmy_info, get_board_summary, new_board_summary_from_ptt_web,
    reset_board_is_popular, update_board_summaries,
};
use crate::types::{NanoTS, PTTWEB_BASE_URL, PTTWEB_HOTBOARD_URL, now_nano_ts, time4_to_nano_ts};
use crate::utils::{backend_get, get_page, merge_url};

const ERR_NO_POPULAR_BOARDS: Error = Error::new("no popular boards from pttweb");

const BULLET: &str = "◎";

/// How long to wait after the index of a board, so that PTT web does not get them all at once.
pub(super) static BOARD_INDEX_INTERVAL: Global<Duration> = Global::new(|| Duration::from_secs(10));

/// Loads the popular boards and those of the white list, and stores them as the popular ones.
pub async fn try_load_ptt_web_popular_boards(c: &Context) -> Result<Vec<BoardSummary>> {
    let update_nano_ts = now_nano_ts();

    // Bail out before reset_board_is_popular: a failed fetch must keep the previous popular list,
    // otherwise /boards/popular is empty until the next successful run.
    let mut boards = load_popular_boards(c, update_nano_ts).await?;
    if boards.is_empty() {
        return Err(ERR_NO_POPULAR_BOARDS);
    }
    let white_list_boards = load_white_list_boards(c, update_nano_ts).await?;

    let mut board_ids: HashSet<_> = boards.iter().map(|each| each.bboard_id.clone()).collect();
    for each in white_list_boards {
        if board_ids.insert(each.bboard_id.clone()) {
            boards.push(each);
        }
    }

    // XXX silent err
    let _ = reset_board_is_popular().await;

    update_board_summaries(&boards, update_nano_ts).await?;
    Ok(boards)
}

async fn load_popular_boards(c: &Context, update_nano_ts: NanoTS) -> Result<Vec<BoardSummary>> {
    let page = get_ptt_web_page(&PTTWEB_HOTBOARD_URL.get()).await;
    let page = page.inspect_err(|e| tracing::error!("unable to get popular boards: e: {e}"))?;

    let mut boards = Vec::new();
    for each in board_entries(&page) {
        if let Ok(board) = load_board(each, update_nano_ts, "", c).await {
            boards.push(board);
        }
    }
    Ok(boards)
}

async fn load_white_list_boards(c: &Context, update_nano_ts: NanoTS) -> Result<Vec<BoardSummary>> {
    let white_list = BRDNAME_WHITE_LIST_MAP.get().unwrap_or_default();
    let mut boards = Vec::new();
    for (brdname, cls_id) in white_list.iter() {
        let url = format!("{}/cls/{cls_id}", PTTWEB_BASE_URL.get());
        let page = get_ptt_web_page(&url).await;
        let page = page
            .inspect_err(|e| tracing::error!("unable to get white-list board: {brdname} e: {e}"))?;

        for each in board_entries(&page) {
            if let Ok(board) = load_board(each, update_nano_ts, brdname, c).await {
                boards.push(board);
                break;
            }
        }
    }
    Ok(boards)
}

async fn get_ptt_web_page(url: &str) -> Result<String> {
    let (status_code, page) = get_page(url).await;
    if status_code >= 400 {
        return Err(ERR_INVALID_STATUS_CODE);
    }
    Ok(decode_utf8(&page?))
}

/// What a page says about a board.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct BoardEntry {
    pub(super) name: String,
    pub(super) n_user: isize,
    pub(super) class: String,
    pub(super) title: String,
    pub(super) board_type: &'static str,
}

/// None for an entry with an empty field, or a title without the bullet: loading it panics, as in
/// Go. The tree of the page cannot be kept while a board is loaded.
pub(super) fn board_entries(page: &str) -> Vec<Option<BoardEntry>> {
    let html = Html::parse_document(page);
    let elements = html.tree.root().descendants().filter_map(ElementRef::wrap);
    let entries = elements.filter(|each| {
        let element = each.value();
        element.name() == "div" && element.attr("class") == Some("b-ent")
    });
    entries.map(parse_board_entry).collect()
}

fn parse_board_entry(node: ElementRef) -> Option<BoardEntry> {
    let mut entry = BoardEntry::default();
    for child in node.descendants().filter_map(ElementRef::wrap) {
        match child.value().attr("class") {
            Some("board-name") => entry.name = first_child_data(child)?,
            Some("board-nuser") => {
                if let Some(n_user) = child.text().last() {
                    entry.n_user = atoi(n_user).unwrap_or(0);
                }
            }
            Some("board-class") => entry.class = first_child_data(child)?,
            Some("board-title") => {
                let title = first_child_data(child)?;
                entry.title = decode_utf8(title.as_bytes().get(BULLET.len()..)?);
                entry.board_type = BULLET;
            }
            _ => {}
        }
    }
    Some(entry)
}

/// `node.FirstChild.Data`.
fn first_child_data(node: ElementRef) -> Option<String> {
    let data = match node.first_child()?.value() {
        Node::Text(text) => text.to_string(),
        Node::Element(element) => element.name().to_string(),
        Node::Comment(comment) => comment.to_string(),
        _ => String::new(),
    };
    Some(data)
}

/// Any board is expected if `expected_board_name` is empty.
async fn load_board(
    entry: Option<BoardEntry>,
    update_nano_ts: NanoTS,
    expected_board_name: &str,
    c: &Context,
) -> Result<BoardSummary> {
    let entry = entry.expect("PTT web shows a board with an empty field");
    let name = &entry.name;
    let is_expected = expected_board_name.is_empty() || name == expected_board_name;
    if name.is_empty() || is_black_listed(name) || !is_expected {
        return Err(ERR_INVALID_BOARDNAME);
    }

    let info = get_board_info(name, c).await.inspect_err(|e| {
        tracing::warn!("unable to get total/lastPosTime from go-pttbbs: boardName: {name} e: {e}")
    });
    let (total, last_post_time) = info.unwrap_or_default();

    let over18 = load_ptt_web_boards_get_is_over18(name, update_nano_ts).await;
    let (is_over18, is_over18_update_nano_ts) = over18.inspect_err(|e| {
        tracing::warn!("unable to get isOver18 from pttweb: boardName: {name} e: {e}")
    })?;

    let mut board = new_board_summary_from_ptt_web(
        name,
        &entry.title,
        entry.board_type,
        &entry.class,
        entry.n_user,
        total,
        last_post_time,
        is_over18,
        is_over18_update_nano_ts,
        update_nano_ts,
    )?;
    setup_lemmy_board(&mut board, c).await?;
    Ok(board)
}

/// The number of articles and the time of the last one.
async fn get_board_info(board_name: &str, c: &Context) -> Result<(isize, NanoTS)> {
    let url_map = HashMap::from([("bid", board_name.to_string())]);
    let url = merge_url(&url_map, LOAD_BOARD_SUMMARY_R);
    let params = LoadBoardSummaryParams {};
    let (_, result_b) = backend_get(c.request(), &url, &params, BTreeMap::new()).await;
    let result_b: LoadBoardSummaryResult = result_b?;
    let board = result_b.expect("the board is null");
    Ok((board.total as isize, time4_to_nano_ts(board.last_post_time)))
}

/// The second value is the time the flag was actually fetched from pttweb. A cache hit must keep
/// the stored value, or the cache never expires.
pub(super) async fn load_ptt_web_boards_get_is_over18(
    board_name: &str,
    update_nano_ts: NanoTS,
) -> Result<(bool, NanoTS)> {
    if let Some(board) = get_board_summary(&board_name.into()).await? {
        let updated = board.is_over18_update_nano_ts;
        if now_nano_ts().0.wrapping_sub(updated.0) < REFRESH_IS_OVER18_NANO_TS.0 {
            return Ok((board.is_over18, updated));
        }
    }

    let url = format!("{}/bbs/{board_name}/index.html", PTTWEB_BASE_URL.get());
    let page = get_ptt_web_page(&url).await;
    tokio::time::sleep(BOARD_INDEX_INTERVAL.get()).await;
    let page =
        page.inspect_err(|e| tracing::error!("unable to get the index of {board_name}: e: {e}"))?;
    Ok((asks_for_over18(&page), update_nano_ts))
}

fn asks_for_over18(page: &str) -> bool {
    let html = Html::parse_document(page);
    let elements = html.tree.root().descendants().filter_map(ElementRef::wrap);
    elements
        .filter(|each| each.value().name() == "script")
        .filter_map(first_child_data)
        .any(|script| script.contains(IS_OVER_18_SUBSTRING))
}

async fn setup_lemmy_board(board: &mut BoardSummary, c: &Context) -> Result<()> {
    let info = get_board_lemmy_info(&board.bboard_id).await?;
    if let Some(info) = info.filter(|info| info.lemmy_id != 0) {
        board.lemmy_id = info.lemmy_id;
        board.lemmy_update_ns = info.lemmy_update_ns;
        return Ok(());
    }

    let (name, title) = (&board.brdname, &board.title);
    let lemmy_board = try_create_board(name, title, board.is_over18, c.request()).await?;
    board.lemmy_id = lemmy_board.community_view.community.id.0 as isize;
    board.lemmy_update_ns = now_nano_ts();
    Ok(())
}
