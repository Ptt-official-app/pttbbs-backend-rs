use super::DEFAULT_MAX_LIST;

/// The upper bound of the `limit` query parameter of list apis. It equals [`DEFAULT_MAX_LIST`] so
/// that one request can never ask for more than a default page, and a value of the client can
/// neither be an allocation size nor turn into an unbounded query.
pub const MAX_LIMIT: isize = DEFAULT_MAX_LIST;

pub fn is_valid_limit(limit: isize) -> bool {
    (1..=MAX_LIMIT).contains(&limit)
}
