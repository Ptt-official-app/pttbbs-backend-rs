use super::*;
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::{ArticleID, BBoardID};
use crate::types::{NanoTS, big5_to_utf8};
use crate::{bson_m, go_struct};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct ArticleEditSummary {
        pub mtime: NanoTS => MTime bson: "mtime_nano_ts";
        pub full_title: String => FullTitle bson: "full_title";
        pub title: String => Title bson: "title";
        pub title_regex: Slice<String> => TitleRegex bson: "title_regex";
        pub class: String => Class bson: "class";

        pub update_nano_ts: NanoTS => UpdateNanoTS bson: "update_nano_ts";
    }
}

impl ArticleEditSummary {
    pub fn new(
        mtime: NanoTS,
        title_raw: &[u8],
        full_title_raw: &[u8],
        the_class_raw: &[u8],
        update_nano_ts: NanoTS,
    ) -> Self {
        let title = big5_to_utf8(title_raw);
        ArticleEditSummary {
            mtime,
            full_title: big5_to_utf8(full_title_raw),
            title_regex: article_title_to_title_regex(&title),
            title,
            class: big5_to_utf8(the_class_raw),
            update_nano_ts,
        }
    }
}

pub async fn update_article_edit_summary(
    board_id: &BBoardID,
    article_id: &ArticleID,
    article_edit_summary: &ArticleEditSummary,
    update_nano_ts: NanoTS,
) -> Result<()> {
    let query = bson_m! {
        ARTICLE_BBOARD_ID_B => *board_id,
        ARTICLE_ARTICLE_ID_B => *article_id,
        ARTICLE_UPDATE_NANO_TS_B => bson_m! { "$lt" => update_nano_ts },
    };
    let article_c = ARTICLE_C.get();
    let r = article_c
        .update_one_only(&query, article_edit_summary)
        .await?;
    if r.matched_count == 0 {
        return Err(ERR_NO_MATCH);
    }
    Ok(())
}
