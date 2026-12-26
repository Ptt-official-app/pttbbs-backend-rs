//! The jobs that copy boards and articles from go-pttbbs, mand and PTT web again and again. Every
//! `retry_*` runs until its [`ShutdownSignal`] is done, but always ends the round that has begun.

mod boards;
pub mod calculate_user_visit;
pub mod consts;
pub mod errors;
pub mod load_article_details;
pub mod load_full_class_boards;
pub mod load_general_articles;
pub mod load_general_boards;
pub mod load_man_article_details;
pub mod load_man_articles;
pub mod load_popular_boards;
pub mod sleep;

#[cfg(test)]
mod go_cases_test;
#[cfg(test)]
mod load_article_details_test;
#[cfg(test)]
mod load_full_class_boards_test;
#[cfg(test)]
mod load_general_articles_test;
#[cfg(test)]
mod load_general_boards_test;
#[cfg(test)]
mod load_man_article_details_test;
#[cfg(test)]
mod load_man_articles_test;
#[cfg(test)]
mod loops_test;
#[cfg(test)]
mod sleep_test;
#[cfg(test)]
mod testinit;

use boards::*;
pub use calculate_user_visit::*;
pub use consts::*;
pub use errors::*;
pub use load_article_details::*;
pub use load_full_class_boards::*;
pub use load_general_articles::*;
pub use load_general_boards::*;
pub use load_man_article_details::*;
pub use load_man_articles::*;
pub use load_popular_boards::*;
pub use sleep::*;
