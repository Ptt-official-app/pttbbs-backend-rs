use crate::go_struct;

go_struct! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct HttpErrResult {
        pub msg: String => Msg;
    }
}
