use crate::dbcs::{MATCH_COMMENT_DELETED_POSTFIX, MATCH_COMMENT_DELETED_PREFIX, md5sum};
use crate::go_struct;
use crate::pttbbs::bbs::UUserID;
use crate::pttbbs::ptttype::COMMENT_TYPE_DELETED;
use crate::schema::Comment;
use crate::types::{CommentID, DEFAULT_COLOR, IS_CARRIAGE_RETURN, NanoTS, Rune};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct DeleteCommentParams {
        pub comment_id: CommentID => CommentID json:"cid" form:"cid" url:"cid";
        pub reason: String => Reason json:"reason" form:"reason" url:"reason";
    }
}

impl DeleteCommentParams {
    /// Turns the comment into the line that tells who deleted it. `_remote_addr` has no effect.
    pub fn to_comment(
        &self,
        mut comment: Comment,
        user_id: &UUserID,
        _remote_addr: &str,
        update_nano_ts: NanoTS,
    ) -> Comment {
        // The owner can be something else than UTF-8, and its bytes count for the md5.
        let utf8 = [
            user_id.0.as_bytes(),
            " 刪除 ".as_bytes(),
            comment.owner.as_bytes(),
            " 的推文: ".as_bytes(),
            self.reason.as_bytes(),
        ]
        .concat();
        let mut rune = Rune {
            utf8: utf8.into(),
            color0: DEFAULT_COLOR,
            color1: DEFAULT_COLOR,
            ..Default::default()
        };
        let is_carriage_return = IS_CARRIAGE_RETURN.get();
        rune.utf8_to_dbcs(&DEFAULT_COLOR, is_carriage_return);
        // The carriage return belongs after the postfix.
        let text = rune.dbcs.strip_suffix(b"\r").unwrap_or(&rune.dbcs).to_vec();
        let end: &[u8] = if is_carriage_return { b"\r" } else { b"" };

        comment.dbcs = [
            MATCH_COMMENT_DELETED_PREFIX,
            &text,
            MATCH_COMMENT_DELETED_POSTFIX,
            end,
        ]
        .concat()
        .into();
        rune.dbcs = text.into();
        comment.content = vec![vec![Some(rune)].into()].into();
        comment.md5 = md5sum(&comment.dbcs);
        comment.delete_reason = self.reason.clone();
        comment.update_nano_ts = update_nano_ts;
        comment.the_type = COMMENT_TYPE_DELETED;
        comment.the_date = Default::default();
        comment
    }
}
