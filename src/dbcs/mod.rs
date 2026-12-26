mod comment;
mod config;
mod config_vars;
mod consts;
mod content;
mod content_block;
mod content_str;
#[allow(clippy::module_inception)]
mod dbcs;
mod dbcs_utf8;
mod edit_distance;
mod edit_script;
mod first_comments;
mod infer_timestamp;
mod integrate_comments;
mod match_comment;
mod match_comment_str;
mod split_article_signature_comments_dbcs;
mod split_article_signature_comments_dbcs_str;
mod state;
mod utils;

pub use comment::*;
pub use config::*;
pub use config_vars::*;
pub use consts::*;
pub use content::*;
pub use content_block::*;
pub use content_str::*;
pub use dbcs::*;
pub use edit_distance::*;
pub use first_comments::*;
pub use infer_timestamp::*;
pub use integrate_comments::*;
pub use match_comment::*;
pub use match_comment_str::*;
pub use split_article_signature_comments_dbcs::*;
pub use split_article_signature_comments_dbcs_str::*;
pub use state::*;
pub use utils::md5sum;

#[cfg(test)]
mod comment_malformed_test;
#[cfg(test)]
mod comment_test;
#[cfg(test)]
mod config_fixture_test;
#[cfg(test)]
mod content_block_test;
#[cfg(test)]
mod content_str_test;
#[cfg(test)]
mod content_test;
#[cfg(test)]
mod dbcs_test;
#[cfg(test)]
mod dbcs_utf8_invalid_test;
#[cfg(test)]
mod dbcs_utf8_test;
#[cfg(test)]
mod edit_distance_large_test;
#[cfg(test)]
mod edit_distance_test;
#[cfg(test)]
mod edit_distance_trim_test;
#[cfg(test)]
mod first_comments_test;
#[cfg(test)]
mod go_cases_test;
#[cfg(test)]
mod integrate_comments_test;
#[cfg(test)]
mod match_comment_str_test;
#[cfg(test)]
mod match_comment_test;
#[cfg(test)]
mod split_article_signature_comments_dbcs_test;
#[cfg(test)]
mod testinit;
