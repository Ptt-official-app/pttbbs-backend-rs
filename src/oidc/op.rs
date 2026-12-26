use crate::go_newtype;

go_newtype! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct ApplicationType(pub isize) with ApplicationType::string;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct AccessTokenType(pub isize) with AccessTokenType::string;
}

pub const APPLICATION_TYPE_WEB: ApplicationType = ApplicationType(0);
pub const APPLICATION_TYPE_USER_AGENT: ApplicationType = ApplicationType(1);
pub const APPLICATION_TYPE_NATIVE: ApplicationType = ApplicationType(2);

pub const ACCESS_TOKEN_TYPE_BEARER: AccessTokenType = AccessTokenType(0);
pub const ACCESS_TOKEN_TYPE_JWT: AccessTokenType = AccessTokenType(1);

impl ApplicationType {
    pub fn string(&self) -> String {
        match *self {
            APPLICATION_TYPE_WEB => "web".to_string(),
            APPLICATION_TYPE_USER_AGENT => "user_agent".to_string(),
            APPLICATION_TYPE_NATIVE => "native".to_string(),
            ApplicationType(other) => format!("ApplicationType({other})"),
        }
    }
}

impl AccessTokenType {
    pub fn string(&self) -> String {
        match *self {
            ACCESS_TOKEN_TYPE_BEARER => "bearer".to_string(),
            ACCESS_TOKEN_TYPE_JWT => "JWT".to_string(),
            AccessTokenType(other) => format!("AccessTokenType({other})"),
        }
    }
}
