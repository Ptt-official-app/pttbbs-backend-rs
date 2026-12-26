use crate::go_newtype;

go_newtype! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct DBCSState(pub isize) with DBCSState::string;
}

pub const DBCS_STATE_NONE: DBCSState = DBCSState(0);
pub const DBCS_STATE_LEAD: DBCSState = DBCSState(1);
pub const DBCS_STATE_TAIL: DBCSState = DBCSState(2);
pub const DBCS_STATE_COLOR: DBCSState = DBCSState(3);

impl DBCSState {
    pub fn string(&self) -> String {
        match *self {
            DBCS_STATE_NONE => "none",
            DBCS_STATE_LEAD => "lead",
            DBCS_STATE_TAIL => "tail",
            DBCS_STATE_COLOR => "color",
            _ => "unknown",
        }
        .to_string()
    }
}
