use super::login::admin_headers;
use super::{CommunityView, ERR_INVALID_BACKEND_STATUS_CODE, lemmy_login, try_lemmy_login};
use crate::go_struct;
use crate::gocompat::Slice;
use crate::gocompat::error::Result;
use crate::types::LEMMY_PREFIX;
use crate::utils::{RequestContext, backend_post};

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct CreateBoardParams {
        pub name: String => Name json:"name";
        pub title: String => Title json:"title";
        pub nsfw: bool => NSFW json:"nsfw";
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct CreateBoardResult {
        pub discussion_languages: Slice<isize> => DiscussionLanguages json:"discussion_languages";
        pub community_view: CommunityView => CommunityView json:"community_view";
    }
}

pub async fn try_create_board(
    name: &str,
    title: &str,
    nsfw: bool,
    c: Option<&RequestContext>,
) -> Result<CreateBoardResult> {
    try_lemmy_login(c).await?;

    match create_board(name, title, nsfw, c).await {
        Err(e) if e == ERR_INVALID_BACKEND_STATUS_CODE => {
            lemmy_login(c).await?;
            create_board(name, title, nsfw, c).await
        }
        result => result,
    }
}

pub async fn create_board(
    name: &str,
    title: &str,
    nsfw: bool,
    c: Option<&RequestContext>,
) -> Result<CreateBoardResult> {
    // https://join-lemmy.org/api/main#tag/Community/operation/CreateCommunity
    let url = LEMMY_PREFIX.get() + "/community";
    let params = CreateBoardParams {
        name: name.to_string(),
        title: title.to_string(),
        nsfw,
    };

    let (status_code, result) = backend_post(c, &url, &params, admin_headers()).await;
    let result = result?;
    if status_code != 200 {
        return Err(ERR_INVALID_BACKEND_STATUS_CODE);
    }
    Ok(result)
}
