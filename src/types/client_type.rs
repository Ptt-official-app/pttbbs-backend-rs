use crate::{go_newtype, go_string_type};

go_newtype! {
    #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct ClientType(pub String);
}

go_string_type!(ClientType);

pub const CLIENT_TYPE_APP: &str = "app";
pub const CLIENT_TYPE_WEB: &str = "web";
