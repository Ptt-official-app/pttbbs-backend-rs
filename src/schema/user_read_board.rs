use super::utils::create_missing;
use super::*;
use crate::db::UpdatePair;
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::pttbbs::bbs::{BBoardID, UUserID};
use crate::types::NanoTS;
use crate::{bson_m, go_struct};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct UserReadBoard {
        pub user_id: UUserID => UserID bson: "user_id";
        pub bboard_id: BBoardID => BBoardID bson: "bid";
        pub read_update_nano_ts: NanoTS => ReadUpdateNanoTS bson: "update_nano_ts";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct UserReadBoardQuery {
        pub user_id: UUserID => UserID bson: "user_id";
        pub bboard_id: BBoardID => BBoardID bson: "bid";
    }
}

pub async fn update_user_read_board(user_read_board: &UserReadBoard) -> Result<()> {
    let query = bson_m! {
        USER_BOARD_USER_ID_B => user_read_board.user_id,
        USER_BOARD_BBOARD_ID_B => user_read_board.bboard_id,
    };
    let user_board_c = USER_BOARD_C.get();
    let r = user_board_c.create_only(&query, user_read_board).await?;
    if r.upserted_count == 1 {
        return Ok(());
    }

    let older = query.with(
        USER_BOARD_READ_UPDATE_NANO_TS_B,
        &bson_m! { "$lt" => user_read_board.read_update_nano_ts },
    );
    user_board_c
        .update_one_only(&older, user_read_board)
        .await?;
    Ok(())
}

pub async fn update_user_read_boards(
    user_read_boards: &[UserReadBoard],
    update_nano_ts: NanoTS,
) -> Result<()> {
    if user_read_boards.is_empty() {
        return Ok(());
    }

    let collection = USER_BOARD_C.get();
    let existing = create_missing(&collection, user_read_boards, |each| UserReadBoardQuery {
        user_id: each.user_id.clone(),
        bboard_id: each.bboard_id.clone(),
    })
    .await?;
    if existing.is_empty() {
        return Ok(());
    }

    let updates: Vec<UpdatePair> = existing
        .into_iter()
        .map(|each| {
            let older = bson_m! {
                USER_BOARD_USER_ID_B => each.user_id,
                USER_BOARD_BBOARD_ID_B => each.bboard_id,
                USER_BOARD_READ_UPDATE_NANO_TS_B => bson_m! { "$lt" => update_nano_ts },
            };
            UpdatePair::new(&older, each)
        })
        .collect();
    collection.bulk_update_one_only(&updates).await?;
    Ok(())
}

pub async fn find_user_read_boards(
    user_id: &UUserID,
    board_ids: &Slice<BBoardID>,
) -> Result<Slice<UserReadBoard>> {
    let query = bson_m! {
        USER_BOARD_USER_ID_B => *user_id,
        USER_BOARD_BBOARD_ID_B => bson_m! { "$in" => *board_ids },
    };
    let fields = get_fields::<UserBoard, UserReadBoard>();
    let user_board_c = USER_BOARD_C.get();
    user_board_c.find(&query, 0, Some(&fields), None).await
}
