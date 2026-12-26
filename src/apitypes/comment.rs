use super::*;
use crate::go_struct;
use crate::gocompat::strconv::atoi;
use crate::gocompat::{GoString, Slice};
use crate::pttbbs::bbs::UUserID;
use crate::pttbbs::ptttype::CommentType;
use crate::schema;
use crate::types::{CommentID, NanoTS, Rune, Time8};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct Comment {
        pub fboard_id: FBoardID => FBoardID json:"bid";
        pub farticle_id: FArticleID => FArticleID json:"aid";
        pub comment_id: CommentID => CommentID json:"cid";
        pub the_type: CommentType => TheType json:"type";
        pub ref_id: CommentID => RefID json:"refid";
        pub is_deleted: bool => IsDeleted json:"deleted";
        pub create_time: Time8 => CreateTime json:"create_time";
        pub sort_time: Time8 => SortTime json:"sort_time";
        /// Cut out of the bytes of the comment, so it can be something else than a user id.
        pub owner: GoString => Owner json:"owner";
        pub content: Slice<Slice<Option<Rune>>> => Content json:"content";
        pub ip: GoString => IP json:"ip";
        /// ip 的中文呈現, 外國則為國家.
        pub host: GoString => Host json:"host";
        pub idx: String => Idx json:"idx";

        pub token_user: UUserID => TokenUser json:"tokenuser";
    }
}

impl Comment {
    pub fn new(comment_db: &schema::Comment, user_id: &UUserID) -> Self {
        Comment {
            fboard_id: to_fboard_id(&comment_db.bboard_id),
            farticle_id: to_farticle_id(&comment_db.article_id),
            comment_id: comment_db.comment_id.clone(),
            the_type: comment_db.the_type,
            ref_id: comment_db.ref_ids.first().cloned().unwrap_or_default(),
            is_deleted: comment_db.is_deleted,
            create_time: comment_db.create_time.to_time8(),
            sort_time: comment_db.sort_time.to_time8(),
            owner: comment_db.owner.clone(),
            content: comment_db.content.clone(),
            ip: comment_db.ip.clone(),
            host: comment_db.host.clone(),
            idx: serialize_comment_idx(comment_db.sort_time, &comment_db.comment_id),

            token_user: user_id.clone(),
        }
    }
}

/// Zero and an empty id if the text is not a serialized index.
pub fn deserialize_comment_idx(the_idx: &str) -> (NanoTS, CommentID) {
    let parts: Vec<&str> = the_idx.split('@').collect();
    let [sort_nano_ts, comment_id] = parts[..] else {
        return Default::default();
    };
    match atoi(sort_nano_ts) {
        Ok(sort_nano_ts) => (NanoTS(sort_nano_ts as i64), comment_id.into()),
        Err(_) => Default::default(),
    }
}

pub fn serialize_comment_idx(sort_nano_ts: NanoTS, comment_id: &CommentID) -> String {
    format!("{}@{comment_id}", sort_nano_ts.0)
}
