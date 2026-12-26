use crate::configutil::Global;

/// How often `write_favorites` was called since `set_is_test()`.
pub static FAVORITES_VERSION: Global<i32> = Global::new(|| 0);

/// How often `get_article_detail` was called. Go starts from 0 in the test binary of each package,
/// while all packages share this one, so a test that depends on it has to set it.
pub static GET_ARTICLE_DETAIL_COUNT: Global<usize> = Global::new(|| 0);
