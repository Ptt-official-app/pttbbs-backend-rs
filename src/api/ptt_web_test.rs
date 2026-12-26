//! Pages of PTT web for the tests, trimmed from docs/examples/static/ptt_cc_websites.

use std::sync::Arc;
use std::time::Duration;

use super::board_utils_load_pttweb_boards::{BoardEntry, board_entries};
use super::*;
use crate::testutil::http_server::{Answer, HttpServer};
use crate::types::{PTTWEB_BASE_URL, PTTWEB_HOTBOARD_URL};

pub const HOT_BOARDS: &str = r#"<html><body><div class="b-list-container">
<div class="b-ent"><a class="board" href="/bbs/Gossiping/index.html">
	<div class="board-name">Gossiping</div>
	<div class="board-nuser"><span class="hl f1">4140</span></div>
	<div class="board-class">綜合</div>
	<div class="board-title">◎[老八] 八卦文學獎</div>
</a></div>
<div class="b-ent"><a class="board" href="/bbs/C_Chat/index.html">
	<div class="board-name">C_Chat</div>
	<div class="board-nuser"><span class="hl">1192</span></div>
	<div class="board-class">閒談</div>
	<div class="board-title">◎如出一轍的女兒</div>
</a></div>
<div class="b-ent"><a class="board" href="/bbs/HatePolitics/index.html">
	<div class="board-name">HatePolitics</div>
	<div class="board-nuser"><span class="hl">900</span></div>
	<div class="board-class">政治</div>
	<div class="board-title">◎[黑特] 政治</div>
</a></div>
</div></body></html>"#;

/// A class page lists other boards of the class; the white list only takes the named one.
pub const CLASS_5: &str = r#"<html><body><div class="b-list-container">
<div class="b-ent"><a class="board" href="/bbs/Gossiping/index.html">
	<div class="board-name">Gossiping</div>
	<div class="board-nuser"><span class="hl f1">4140</span></div>
	<div class="board-class">綜合</div>
	<div class="board-title">◎[老八] 八卦文學獎</div>
</a></div>
<div class="b-ent"><a class="board" href="/bbs/Baseball/index.html">
	<div class="board-name">Baseball</div>
	<div class="board-nuser"><span class="hl">800</span></div>
	<div class="board-class">棒球</div>
	<div class="board-title">◎[棒球] 野球</div>
</a></div>
<div class="b-ent"><a class="board" href="/bbs/Stock/index.html">
	<div class="board-name">Stock</div>
	<div class="board-nuser"><span class="hl">700</span></div>
	<div class="board-class">學術</div>
	<div class="board-title">◎[股票] 股票板</div>
</a></div>
</div></body></html>"#;

pub const OVER18_INDEX: &str = r#"<html><head><script>
(() => {
    if (document.cookie.indexOf('over18=1') === -1) {
	location = 'https://www.ptt.cc/ask/over18?from=' + encodeURIComponent(location.pathname);
    }
})();
</script></head><body></body></html>"#;

pub const NORMAL_INDEX: &str = r#"<html><head><script>
(() => { console.log('index'); })();
</script></head><body></body></html>"#;

/// PTT web with fixed pages, and 404 for the others. Dropping it brings back the real addresses.
pub struct FakePttWeb {
    _server: HttpServer,
    addresses: [String; 2],
}

impl FakePttWeb {
    pub fn start(pages: &'static [(&str, &str)]) -> Self {
        let server = HttpServer::start(|request| {
            let page = pages.iter().find(|(path, _)| *path == request.target);
            page.map_or(Answer::new(404, "404 page not found\n"), |(_, page)| {
                Answer::new(200, page)
            })
        });
        BOARD_INDEX_INTERVAL.set(Duration::ZERO);
        FakePttWeb {
            addresses: [
                PTTWEB_HOTBOARD_URL.replace(format!("{}/bbs/HotBoards.html", server.url)),
                PTTWEB_BASE_URL.replace(server.url.clone()),
            ],
            _server: server,
        }
    }
}

impl Drop for FakePttWeb {
    fn drop(&mut self) {
        let [hot_boards, base] = std::mem::take(&mut self.addresses);
        PTTWEB_HOTBOARD_URL.set(hot_boards);
        PTTWEB_BASE_URL.set(base);
        BOARD_INDEX_INTERVAL.reset();
    }
}

/// `setup_test` puts the lists back.
pub fn use_brdname_lists(white_list: &[(&str, isize)], black_list: &[&str]) {
    let white_list = white_list.iter();
    let white_list = white_list.map(|(brdname, cls_id)| (brdname.to_string(), *cls_id));
    BRDNAME_WHITE_LIST_MAP.set(Some(Arc::new(white_list.collect())));
    let black_list = black_list.iter().map(|brdname| (brdname.to_string(), true));
    BRDNAME_BLACK_LIST_MAP.set(Some(Arc::new(black_list.collect())));
}

fn entry_of(fields: &str) -> Option<BoardEntry> {
    let page = format!("<div class=\"b-ent\"><a>{fields}</a></div>");
    let [entry] = board_entries(&page).try_into().unwrap();
    entry
}

#[test]
fn an_entry_has_what_the_page_says() {
    let entry = |name: &str, n_user, class: &str, title: &str, board_type| {
        Some(BoardEntry {
            name: name.into(),
            n_user,
            class: class.into(),
            title: title.into(),
            board_type,
        })
    };
    for (fields, want) in [
        ("", entry("", 0, "", "", "")),
        (
            r#"<p class="board-name">A&amp;B</p>"#,
            entry("A&B", 0, "", "", ""),
        ),
        (
            r#"<p class="board-name"><b>A</b></p>"#,
            entry("b", 0, "", "", ""),
        ),
        (r#"<p class="board-name x">A</p>"#, entry("", 0, "", "", "")),
        (
            r#"<p class="board-nuser">12</p>"#,
            entry("", 12, "", "", ""),
        ),
        (
            r#"<p class="board-nuser">1<i>2</i></p>"#,
            entry("", 2, "", "", ""),
        ),
        (
            r#"<p class="board-nuser">1<i>x</i></p>"#,
            entry("", 0, "", "", ""),
        ),
        (
            r#"<p class="board-nuser"> 12</p>"#,
            entry("", 0, "", "", ""),
        ),
        (r#"<p class="board-nuser"></p>"#, entry("", 0, "", "", "")),
        (
            r#"<p class="board-class">綜合 </p>"#,
            entry("", 0, "綜合 ", "", ""),
        ),
        (
            r#"<p class="board-title">◎標題</p>"#,
            entry("", 0, "", "標題", "◎"),
        ),
        (
            r#"<p class="board-title">abc題</p>"#,
            entry("", 0, "", "題", "◎"),
        ),
        (r#"<p class="board-title">◎</p>"#, entry("", 0, "", "", "◎")),
        // The title is too short, or the field is empty.
        (r#"<p class="board-title">ab</p>"#, None),
        (r#"<p class="board-title"></p>"#, None),
        (r#"<p class="board-name"></p>"#, None),
        (r#"<p class="board-class"></p>"#, None),
    ] {
        assert_eq!(entry_of(fields), want, "{fields}");
    }
}

#[test]
fn only_a_div_with_exactly_the_class_is_an_entry() {
    let page =
        r#"<div class="b-ent"></div><div class="b-ent x"></div><p class="b-ent"></p><div></div>"#;
    assert_eq!(board_entries(page).len(), 1);
}
