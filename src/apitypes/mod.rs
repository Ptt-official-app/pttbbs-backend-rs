//! What the API returns to the frontend, and the parameters that several APIs share.

mod article_comment;
mod article_summary;
mod board_detail;
mod board_summary;
mod comment;
mod delete_comment_params;
mod errors;
mod farticle_id;
mod fboard_id;
mod man_article_summary;
mod reply_comment;
mod user_board_info;
mod utils;

pub use article_comment::*;
pub use article_summary::*;
pub use board_detail::*;
pub use board_summary::*;
pub use comment::*;
pub use delete_comment_params::*;
pub use errors::*;
pub use farticle_id::*;
pub use fboard_id::*;
pub use man_article_summary::*;
pub use reply_comment::*;
pub use user_board_info::*;
pub use utils::*;

#[cfg(test)]
mod article_summary_test;
#[cfg(test)]
mod board_summary_json_test;
#[cfg(test)]
mod delete_comment_params_test;
#[cfg(test)]
mod fboard_id_test;
#[cfg(test)]
mod go_cases_test;
#[cfg(test)]
mod reply_comment_test;
#[cfg(test)]
mod utils_test;
