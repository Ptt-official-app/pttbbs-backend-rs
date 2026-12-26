use super::*;

// CI has neither variable. The Docker build gives both.
#[test]
fn the_versions_are_those_that_the_build_was_given() {
    let version = option_env!("PTTBBS_BACKEND_VERSION");
    assert_eq!(VERSION.get(), version.unwrap_or_default());
    let git_version = option_env!("PTTBBS_BACKEND_GIT_VERSION");
    assert_eq!(GIT_VERSION.get(), git_version.unwrap_or_default());
}
