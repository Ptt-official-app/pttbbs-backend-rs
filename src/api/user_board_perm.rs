use super::{
    ERR_BOARD_BLOCKED, ERR_BOARD_BUCKET, ERR_BOARD_REPORTED, ERR_INVALID_USER, ERR_NO_BOARD,
    ERR_NO_USER, ERR_NOT_FRIEND, ERR_PERM_BOARD_CREATE_PERMISSION, ERR_PERM_BOARD_EDIT_PERMISSION,
    ERR_PERM_BOARD_POST_LOGIN_DAYS, ERR_PERM_BOARD_POST_PERMISSION, ERR_PERM_BOARD_POST_POST,
    ERR_PERM_BOARD_POST_POST_LIMIT, ERR_PERM_BOARD_POST_RESTRICTED,
    ERR_PERM_BOARD_POST_VIOLATE_LAW, ERR_PERM_BOARD_READ_BLOCKED, ERR_PERM_BOARD_READ_HIDDEN,
    ERR_PERM_BOARD_READ_NOT_OVER18, ERR_PERM_BOARD_READ_PERMISSION, ERR_PERM_BOARD_READ_REPORTED,
    ERR_PERM_POST_READ_ONLY, UserInfo, err_board_cooldown, err_board_posttime, err_flood_reject,
    get_user_perm_info,
};
use crate::gocompat::error::{Error, Result};
use crate::pttbbs::bbs::{BBoardID, UUserID};
use crate::pttbbs::ptttype::{
    BN_ALLHIDPOST_S, BN_ALLPOST_S, BN_SECURITY_S, BRD_COOLDOWN, BRD_GUESTPOST, BRD_HIDE,
    BRD_POSTMASK, BRD_RESTRICTEDPOST, DEFAULT_BOARD, PERM_BM, PERM_BOARD, PERM_POLICE,
    PERM_POLICE_MAN, PERM_POST, PERM_SYSOP, PERM_VIOLATELAW,
};
use crate::schema::{
    BoardPermInfo, UserBoard, UserPermInfo, find_user_board, get_board_perm_info,
    update_user_posttime,
};
use crate::types::{NanoTS, POSTTIME_REJECT, now_nano_ts};

/// Why the user may read the board. All are false for a normal user.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UserBoardPermReadable {
    pub is_sysop: bool,
    pub is_police: bool,
    pub is_bm: bool,
    pub is_board_friend: bool,
}

pub struct CooldownLimit {
    pub n_user: isize,
    pub posttime: isize,
}

pub const COOLDOWN_LIMIT: [CooldownLimit; 4] = [
    CooldownLimit {
        n_user: 4000,
        posttime: 1,
    },
    CooldownLimit {
        n_user: 2000,
        posttime: 2,
    },
    CooldownLimit {
        n_user: 1000,
        posttime: 3,
    },
    CooldownLimit {
        n_user: 0,
        posttime: 10,
    },
];

pub async fn check_user_board_perm_creatable(user: &UserInfo) -> Result<()> {
    let user_perm_info = find_user_perm_info(user, ERR_INVALID_USER).await?;
    check_user_board_perm_creatable_core(&user_perm_info)
}

pub fn check_user_board_perm_creatable_core(user_perm_info: &UserPermInfo) -> Result<()> {
    if user_perm_info
        .userlevel
        .has_user_perm(PERM_SYSOP | PERM_BOARD)
    {
        return Ok(());
    }
    Err(ERR_PERM_BOARD_CREATE_PERMISSION)
}

async fn find_user_perm_info(user: &UserInfo, not_found: Error) -> Result<UserPermInfo> {
    let user_perm_info = get_user_perm_info(&user.user_id).await?;
    let mut user_perm_info = user_perm_info.ok_or(not_found)?;
    user_perm_info.over18 &= user.is_over18;
    Ok(user_perm_info)
}

/// Everything that decides about a user on a board.
struct Subject {
    user_perm_info: UserPermInfo,
    board_perm_info: BoardPermInfo,
    user_board_info: UserBoard,
    readable: UserBoardPermReadable,
}

async fn find_readable(user: &UserInfo, board_id: &BBoardID, no_user: Error) -> Result<Subject> {
    let user_id = &user.user_id;
    let user_perm_info = find_user_perm_info(user, no_user).await?;
    let board_perm_info = get_board_perm_info(board_id).await?.ok_or(ERR_NO_BOARD)?;
    let user_board_info = find_user_board(user_id, board_id).await?;
    let readable = check_user_board_perm_readable_core(
        user_id,
        &user_perm_info,
        &board_perm_info,
        Some(&user_board_info),
    );
    Ok(Subject {
        readable: readable.await?,
        user_perm_info,
        board_perm_info,
        user_board_info,
    })
}

/// https://github.com/ptt/pttbbs/blob/master/mbbsd/board.c#L185
pub async fn check_user_board_perm_readable(
    user: &UserInfo,
    board_id: &BBoardID,
) -> Result<UserBoardPermReadable> {
    let subject = find_readable(user, board_id, ERR_NO_USER).await?;
    Ok(subject.readable)
}

/// https://github.com/ptt/pttbbs/blob/master/mbbsd/board.c#L185
pub async fn check_user_board_perm_readable_core(
    user_id: &UUserID,
    user_perm_info: &UserPermInfo,
    board_perm_info: &BoardPermInfo,
    user_board_info: Option<&UserBoard>,
) -> Result<UserBoardPermReadable> {
    let userlevel = user_perm_info.userlevel;

    // 1. if the user is SYSOP: can read, edit, post.
    if userlevel.has_user_perm(PERM_SYSOP) {
        return Ok(UserBoardPermReadable {
            is_sysop: true,
            ..Default::default()
        });
    }

    // 2. if is POLICE or POLICE_MAN and  board is BM-board: can read, edit, post.
    if board_perm_info.level.has_user_perm(PERM_BM)
        && userlevel.has_user_perm(PERM_POLICE | PERM_POLICE_MAN)
    {
        return Ok(UserBoardPermReadable {
            is_police: true,
            ..Default::default()
        });
    }

    // 3. if is BM: can read and edit
    if check_board_bm(user_id, &board_perm_info.bms, &board_perm_info.parent_id).await? {
        return Ok(UserBoardPermReadable {
            is_bm: true,
            ..Default::default()
        });
    }

    // 4. if is hidden board
    if board_perm_info.brd_attr.has_perm(BRD_HIDE) && check_board_friend(user_board_info).is_err() {
        return Err(ERR_PERM_BOARD_READ_HIDDEN);
    }

    // 5. if user blocks board
    if check_board_blocked(user_board_info).is_err() {
        return Err(ERR_PERM_BOARD_READ_BLOCKED);
    }

    // 6. if user reports board
    if check_board_reported(user_board_info).is_err() {
        return Err(ERR_PERM_BOARD_READ_REPORTED);
    }

    // 7. require age over 18
    if board_perm_info.is_over18 && !user_perm_info.over18 {
        return Err(ERR_PERM_BOARD_READ_NOT_OVER18);
    }

    // 8. board perm meets user perm
    if !meets_board_level(user_perm_info, board_perm_info) {
        return Err(ERR_PERM_BOARD_READ_PERMISSION);
    }

    Ok(UserBoardPermReadable::default())
}

fn meets_board_level(user_perm_info: &UserPermInfo, board_perm_info: &BoardPermInfo) -> bool {
    let level = board_perm_info.level;
    level.0 == 0
        || board_perm_info.brd_attr.has_perm(BRD_POSTMASK)
        || user_perm_info.userlevel.has_user_perm(level)
}

/// https://github.com/ptt/pttbbs/blob/master/mbbsd/cache.c#L209
pub async fn check_user_board_perm_postable(user: &UserInfo, board_id: &BBoardID) -> Result<()> {
    find_postable(user, board_id).await?;
    Ok(())
}

async fn find_postable(user: &UserInfo, board_id: &BBoardID) -> Result<UserBoardPermReadable> {
    let subject = find_readable(user, board_id, ERR_INVALID_USER).await?;
    check_user_board_perm_postable_core(
        &user.user_id,
        board_id,
        &subject.user_perm_info,
        &subject.board_perm_info,
        Some(&subject.user_board_info),
        &subject.readable,
    )
    .await?;
    Ok(subject.readable)
}

/// https://github.com/ptt/pttbbs/blob/master/mbbsd/cache.c#L209
pub async fn check_user_board_perm_postable_core(
    user_id: &UUserID,
    board_id: &BBoardID,
    user_perm_info: &UserPermInfo,
    board_perm_info: &BoardPermInfo,
    user_board_info: Option<&UserBoard>,
    user_board_perm_readable: &UserBoardPermReadable,
) -> Result<()> {
    check_read_only_board(board_perm_info)?;

    // 1. if the user is SYSOP: can post
    if user_board_perm_readable.is_sysop {
        return Ok(());
    }

    // 2. if is banned by board
    check_banned_by_board(user_board_info)?;

    // 3. if is default-board (SYSOP): can post
    if board_id.0 == DEFAULT_BOARD {
        return Ok(());
    }

    // 4. if guest posttable
    let brd_attr = board_perm_info.brd_attr;
    if brd_attr.has_perm(BRD_GUESTPOST) {
        return Ok(());
    }

    // 5. no post permission
    let userlevel = user_perm_info.userlevel;
    if !userlevel.has_user_perm(PERM_POST) {
        return Err(ERR_PERM_BOARD_POST_POST);
    }

    // 6. allow only board-friend
    //
    // 6.1. hidden board already checked in read.
    if !brd_attr.has_perm(BRD_HIDE)
        && brd_attr.has_perm(BRD_RESTRICTEDPOST)
        && check_board_friend(user_board_info).is_err()
    {
        return Err(ERR_PERM_BOARD_POST_RESTRICTED);
    }

    // 7. violate law
    if userlevel.has_user_perm(PERM_VIOLATELAW) {
        if board_perm_info.level.has_user_perm(PERM_VIOLATELAW) {
            return Ok(());
        }
        return Err(ERR_PERM_BOARD_POST_VIOLATE_LAW);
    }

    // 8. board perm meets user perm
    if !meets_board_level(user_perm_info, board_perm_info) {
        return Err(ERR_PERM_BOARD_POST_PERMISSION);
    }

    // 9. board post restrictions
    check_board_restriction(user_perm_info, board_perm_info)?;

    // 10. check cooldown
    check_cooldown(user_id, user_perm_info, board_perm_info).await
}

pub async fn check_user_board_perm_editable(user: &UserInfo, board_id: &BBoardID) -> Result<()> {
    let readable = find_postable(user, board_id).await?;
    if readable.is_bm || readable.is_sysop {
        return Ok(());
    }
    Err(ERR_PERM_BOARD_EDIT_PERMISSION)
}

pub fn check_board_friend(user_board_info: Option<&UserBoard>) -> Result<()> {
    if user_board_info.is_some_and(|info| info.board_friend) {
        return Ok(());
    }
    Err(ERR_NOT_FRIEND)
}

pub fn check_board_blocked(user_board_info: Option<&UserBoard>) -> Result<()> {
    if user_board_info.is_some_and(|info| info.board_blocked) {
        return Err(ERR_BOARD_BLOCKED);
    }
    Ok(())
}

pub fn check_board_reported(user_board_info: Option<&UserBoard>) -> Result<()> {
    if user_board_info.is_some_and(|info| info.board_reported) {
        return Err(ERR_BOARD_REPORTED);
    }
    Ok(())
}

/// https://github.com/ptt/pttbbs/blob/master/mbbsd/board.c#L59
pub fn check_read_only_board(board_perm_info: &BoardPermInfo) -> Result<()> {
    if [BN_ALLPOST_S, BN_SECURITY_S, BN_ALLHIDPOST_S].contains(&&*board_perm_info.brdname) {
        return Err(ERR_PERM_POST_READ_ONLY);
    }
    Ok(())
}

/// https://github.com/ptt/pttbbs/blob/master/mbbsd/acl.c#L75
pub fn check_banned_by_board(user_board_info: Option<&UserBoard>) -> Result<()> {
    let Some(user_board_info) = user_board_info else {
        panic!("only a user with a record of the board can be checked");
    };
    if user_board_info.board_bucket_expire_nano_ts > now_nano_ts() {
        return Err(ERR_BOARD_BUCKET);
    }
    Ok(())
}

/// The BMs of the classes above the board are BMs of the board.
pub async fn check_board_bm(
    user_id: &UUserID,
    bms: &[UUserID],
    board_parent_id: &BBoardID,
) -> Result<bool> {
    if bms.contains(user_id) {
        return Ok(true);
    }
    let mut board_parent_id = board_parent_id.clone();
    while !board_parent_id.0.is_empty() {
        let Some(board_perm_info) = get_board_perm_info(&board_parent_id).await? else {
            return Ok(false);
        };
        if board_perm_info.bms.contains(user_id) {
            return Ok(true);
        }
        board_parent_id = board_perm_info.parent_id;
    }
    Ok(false)
}

/// https://github.com/ptt/pttbbs/blob/master/mbbsd/cal.c#L6
pub fn check_board_restriction(
    user_perm_info: &UserPermInfo,
    board_perm_info: &BoardPermInfo,
) -> Result<()> {
    if user_perm_info.numlogindays / 10 < board_perm_info.post_limit_logins {
        return Err(ERR_PERM_BOARD_POST_LOGIN_DAYS);
    }
    if user_perm_info.bad_post > 255 - board_perm_info.post_limit_badpost {
        return Err(ERR_PERM_BOARD_POST_POST_LIMIT);
    }
    Ok(())
}

/// https://github.com/ptt/pttbbs/blob/master/mbbsd/bbs.c#L4244
pub async fn check_cooldown(
    user_id: &UUserID,
    user_perm_info: &UserPermInfo,
    board_perm_info: &BoardPermInfo,
) -> Result<()> {
    let cooldown_nano_ts = user_perm_info.cooldown_nano_ts.0;
    let diff_nano_ts = NanoTS(cooldown_nano_ts.wrapping_sub(now_nano_ts().0));
    let posttime = user_perm_info.posttime;
    let is_expired = diff_nano_ts.0 < 0;
    if is_expired {
        if posttime > 0 {
            let _ = update_user_posttime(user_id, 0).await;
        }
        return Ok(());
    }

    if user_perm_info.userlevel.has_user_perm(PERM_SYSOP) {
        return Ok(());
    }

    if board_perm_info.brd_attr.has_perm(BRD_COOLDOWN) {
        return Err(err_board_cooldown(diff_nano_ts));
    }

    if posttime == POSTTIME_REJECT {
        return Err(err_board_posttime(diff_nano_ts));
    }

    let is_reached =
        |each: &CooldownLimit| board_perm_info.n_user >= each.n_user && posttime >= each.posttime;
    if COOLDOWN_LIMIT.iter().any(is_reached) {
        return Err(err_flood_reject(diff_nano_ts));
    }

    Ok(())
}
