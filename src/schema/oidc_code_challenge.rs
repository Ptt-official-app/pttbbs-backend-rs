use crate::go_struct;

go_struct! {
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct OIDCCodeChallenge {
        pub challenge: String => Challenge json: "challenge";
        pub method: String => Method json: "method";
    }
}
