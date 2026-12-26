use crate::dbcs::{REPLY_STEP_NANO_TS, md5sum, utf8_to_dbcs};
use crate::go_struct;
use crate::gocompat::{Bytes, Slice};
use crate::pttbbs::bbs::{ArticleID, BBoardID, UUserID};
use crate::pttbbs::ptttype::COMMENT_TYPE_REPLY;
use crate::schema::Comment;
use crate::types::{CommentID, NanoTS, Rune, to_reply_id};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct ReplyCommentParams {
        pub comment_id: CommentID => CommentID json:"cid" form:"cid" url:"cid";
        pub content: Slice<Slice<Option<Rune>>> => Content
            json:"content" form:"content" url:"content";
    }
}

impl ReplyCommentParams {
    /// referring to `parse_reply` and `EDBlock::forward_infer_ts` in dbcs.
    pub fn to_comment(
        mut self,
        user_id: &UUserID,
        remote_addr: &str,
        board_id: &BBoardID,
        article_id: &ArticleID,
        comment_sort_time: NanoTS,
        update_nano_ts: NanoTS,
    ) -> Comment {
        let reply_dbcs = join_lines(&utf8_to_dbcs(&mut self.content));
        let reply_sort_time = comment_sort_time + REPLY_STEP_NANO_TS;

        let mut reply_comment = Comment {
            bboard_id: board_id.clone(),
            article_id: article_id.clone(),
            comment_id: to_reply_id(&self.comment_id),
            the_type: COMMENT_TYPE_REPLY,
            ref_ids: vec![self.comment_id].into(),
            create_time: update_nano_ts,
            owner: user_id.0.as_str().into(),
            content: self.content,
            ip: remote_addr.into(),
            md5: md5sum(&reply_dbcs),

            new_create_time: update_nano_ts,
            dbcs: reply_dbcs,

            edit_nano_ts: update_nano_ts,
            update_nano_ts,
            ..Default::default()
        };
        reply_comment.set_sort_time(reply_sort_time);
        reply_comment
    }
}

/// `bytes.Join`: nil for a single empty line, which is stored as null.
fn join_lines(lines: &[Bytes]) -> Bytes {
    match lines {
        [line] if line.is_empty() => Bytes::nil(),
        _ => {
            let lines: Vec<&[u8]> = lines.iter().map(|line| &**line).collect();
            lines.join(&b'\n').into()
        }
    }
}
