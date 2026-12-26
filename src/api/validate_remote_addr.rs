pub fn is_valid_remote_addr(remote_addr: &str) -> bool {
    #[cfg(test)]
    if super::testinit::is_test() {
        return true;
    }
    !remote_addr.is_empty()
}

/// Whether the request comes from the server itself, for operator-only apis.
pub fn is_local_remote_addr(remote_addr: &str) -> bool {
    matches!(remote_addr, "127.0.0.1" | "::1" | "localhost")
}
